// Pure parts of the release-age check: lockfile parsing, the age policies and the verdict. No I/O here.

/** A package version from a public registry. */
export interface Pkg {
	registry: 'crates.io' | 'npm';
	name: string;
	version: string;
}

/** A package version and when its registry says it was published. */
export interface Published extends Pkg {
	published: Date;
}

/** How old a new version must be, and the versions let in early. */
export interface Policy {
	minAgeMs: number;
	/** Versions let in early, each one exact: `name@1.2.3` or `@scope/name@1.2.3`. */
	exclude: string[];
}

const DAY_MS = 24 * 60 * 60 * 1000;
const SEMVER = /^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]+)?$/;
const CRATES_IO = new Set([
	'registry+https://github.com/rust-lang/crates.io-index',
	'sparse+https://index.crates.io/'
]);

export const label = (p: Pkg) => `${p.name}@${p.version}`;
const id = (p: Pkg) => `${p.registry} ${label(p)}`;

/** crates.io packages in a Cargo.lock. Workspace, path, git and other-registry packages are left out. */
export function cargoLockPackages(text: string): Pkg[] {
	const out: Pkg[] = [];
	for (const block of text.split(/^\[\[package\]\]\s*$/m).slice(1)) {
		const field = (key: string) => new RegExp(`^${key} = "([^"]*)"\\s*$`, 'm').exec(block)?.[1];
		const [name, version, source] = [field('name'), field('version'), field('source')];
		if (name && version && source && CRATES_IO.has(source))
			out.push({ registry: 'crates.io', name, version });
	}
	return out;
}

/** The packages of a pnpm-lock.yaml, split by where they come from. */
export interface PnpmPackages {
	/** From the npm registry: their `resolution` holds only an `integrity`. */
	registry: Pkg[];
	/** From a tarball URL or a git repository, which no release age covers: `name@spec`. */
	exotic: string[];
}

/**
 * The packages in the `packages:` section of every YAML document in a pnpm-lock.yaml (pnpm 12 writes one for the
 * package manager itself and one for the workspace). Local directory packages are left out.
 */
export function pnpmLockPackages(text: string): PnpmPackages {
	const out: PnpmPackages = { registry: [], exotic: [] };
	let inPackages = false;
	let spec: string | undefined;
	for (const line of text.split(/\r?\n/)) {
		if (/^\S/.test(line)) {
			inPackages = line.trimEnd() === 'packages:';
			spec = undefined;
			continue;
		}
		if (!inPackages) continue;
		const entry = /^ {2}'?([^'\s][^']*?)'?:\s*$/.exec(line);
		if (entry) {
			spec = entry[1]!;
			continue;
		}
		const resolution = /^ {4}resolution: \{(.*)\}\s*$/.exec(line);
		if (!resolution || spec === undefined) continue;
		const fields = new Map(
			resolution[1]!.split(',').map((part) => {
				const colon = part.indexOf(':');
				return [part.slice(0, colon).trim(), part.slice(colon + 1).trim()] as const;
			})
		);
		const at = spec.lastIndexOf('@');
		const version = spec.slice(at + 1);
		if (fields.size === 1 && fields.has('integrity') && at > 0 && SEMVER.test(version)) {
			out.registry.push({ registry: 'npm', name: spec.slice(0, at), version });
		} else if (fields.get('type') !== 'directory') {
			out.exotic.push(spec);
		}
		spec = undefined;
	}
	return out;
}

/** The versions in `head` that `base` does not have. */
export function added(base: Pkg[], head: Pkg[]): Pkg[] {
	const before = new Set(base.map(id));
	const seen = new Set<string>();
	return head.filter((p) => {
		const key = id(p);
		if (before.has(key) || seen.has(key)) return false;
		seen.add(key);
		return true;
	});
}

/**
 * A Cargo duration such as `3 days`, in milliseconds: an integer and one of seconds, minutes, hours, days, weeks or
 * months (singular too), or `0`. A month counts as 30 days.
 */
export function parseCargoDuration(text: string): number {
	const value = text.trim();
	if (value === '0') return 0;
	const match = /^(\d+)\s*(second|minute|hour|day|week|month)s?$/.exec(value);
	if (!match) throw new Error(`not a Cargo duration: "${text}"`);
	const unit = {
		second: 1000,
		minute: 60_000,
		hour: 3_600_000,
		day: DAY_MS,
		week: 7 * DAY_MS,
		month: 30 * DAY_MS
	};
	return Number(match[1]) * unit[match[2] as keyof typeof unit];
}

/** The `[registry]` table of `.cargo/config.toml`: `min-publish-age` (crates.io) wins over `global-min-publish-age`. */
export function cargoMinAge(configToml: string): number {
	const table = tomlTable(configToml, 'registry');
	const value = (key: string) => new RegExp(`^${key}\\s*=\\s*"([^"]*)"`, 'm').exec(table)?.[1];
	const age = value('min-publish-age') ?? value('global-min-publish-age');
	if (age === undefined) throw new Error('.cargo/config.toml sets no [registry] global-min-publish-age');
	return parseCargoDuration(age);
}

/** `exclude` from `[workspace.metadata.release-age]` in the root Cargo.toml: crates let in before their age. */
export function cargoExclude(cargoToml: string): string[] {
	const table = tomlTable(cargoToml, 'workspace.metadata.release-age').replaceAll(/#.*$/gm, '');
	const list = /^exclude\s*=\s*\[([^\]]*)\]/m.exec(table)?.[1] ?? '';
	return [...list.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
}

/** `minimumReleaseAge` (minutes) and `minimumReleaseAgeExclude` from pnpm-workspace.yaml. */
export function pnpmPolicy(workspaceYaml: string): Policy {
	const minutes = /^minimumReleaseAge:\s*(\d+)\s*$/m.exec(workspaceYaml)?.[1];
	if (minutes === undefined) throw new Error('pnpm-workspace.yaml sets no minimumReleaseAge');
	const exclude: string[] = [];
	const flow = /^minimumReleaseAgeExclude:\s*\[(.*)\]/m.exec(workspaceYaml)?.[1];
	if (flow !== undefined) {
		exclude.push(
			...flow
				.split(',')
				.map((item) => item.trim().replaceAll(/^['"]|['"]$/g, ''))
				.filter(Boolean)
		);
	}
	const block =
		/^minimumReleaseAgeExclude:[ \t]*\n((?:[ \t]*-.*\n?|[ \t]*#.*\n?)*)/m.exec(workspaceYaml)?.[1] ?? '';
	for (const item of block.matchAll(/^[ \t]*-\s*['"]?([^'"#\s]+)['"]?/gm)) exclude.push(item[1]!);
	return { minAgeMs: Number(minutes) * 60_000, exclude };
}

/** The stricter of two policies' minimum ages, with the exclusions of the second. */
export function stricter(base: Policy, head: Policy): Policy {
	return { minAgeMs: Math.max(base.minAgeMs, head.minAgeMs), exclude: head.exclude };
}

/** One exact version of one package, as `name@version` or `@scope/name@version`, and nothing wider. */
const EXACT_VERSION =
	/^(?:@[a-z0-9][a-z0-9._-]*\/)?[A-Za-z0-9][A-Za-z0-9._-]*@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

/**
 * The exclusions that do not name one exact version. A bare name, a scope such as `@scope/*` or a range would let
 * every later version skip the age check, so the check refuses them (docs/specs/supply-chain.md, Exceptions).
 */
export function inexactExclusions(exclude: string[]): string[] {
	return exclude.filter((entry) => !EXACT_VERSION.test(entry));
}

/** Whether an exclusion lets this version in early: only an entry naming exactly this version does. */
export function excluded(p: Pkg, exclude: string[]): boolean {
	return exclude.includes(label(p));
}

/** The new versions younger than their registry's minimum age, with a reason each. */
export function tooYoung(
	versions: Published[],
	policies: Record<Pkg['registry'], Policy>,
	now: Date
): string[] {
	return versions
		.filter((p) => !excluded(p, policies[p.registry].exclude))
		.filter((p) => now.getTime() - p.published.getTime() < policies[p.registry].minAgeMs)
		.map((p) => {
			const hours = Math.floor((now.getTime() - p.published.getTime()) / 3_600_000);
			const need = Math.round(policies[p.registry].minAgeMs / 3_600_000);
			return `${p.registry} ${label(p)} was published ${hours} h ago (${p.published.toISOString()}); the minimum is ${need} h`;
		});
}

/** Path of a crate in the crates.io sparse index, e.g. `se/rd/serde`, `3/l/log`, `2/cc`. */
export function sparseIndexPath(name: string): string {
	const n = name.toLowerCase();
	if (n.length <= 2) return `${n.length}/${n}`;
	if (n.length === 3) return `3/${n[0]}/${n}`;
	return `${n.slice(0, 2)}/${n.slice(2, 4)}/${n}`;
}

/** The text of one `[name]` table, up to the next table header. */
function tomlTable(toml: string, name: string): string {
	const lines = toml.split(/\r?\n/);
	const start = lines.findIndex((l) => l.trim() === `[${name}]`);
	if (start < 0) return '';
	const end = lines.findIndex((l, i) => i > start && /^\s*\[/.test(l));
	return lines.slice(start + 1, end < 0 ? undefined : end).join('\n');
}
