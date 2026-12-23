// Pure parts of the dependency health check (NFR-MNT-07): which direct dependencies are two or more major versions
// behind, and since when. No I/O here.
import { type Pkg } from './release-age.ts';

/** A package that a manifest of this repository names, with the lowest version it asks for. */
export interface Direct extends Pkg {
	/** The manifests that name it at this major version. */
	manifests: string[];
}

/** A dependency that may stay behind, and the issue that says why. */
export interface Exception {
	registry: string;
	name: string;
	reason: string;
	issue: string;
}

export const MAX_DAYS = 90;
const DAY_MS = 24 * 60 * 60 * 1000;
const ISSUE = /^https:\/\/github\.com\/Shumini\/Chesson\/issues\/\d+$/i;

/** What a breaking release changes: `2` in 2.x.y, and `0.44` in 0.44.x, because before 1.0 the minor version does it. */
export function major(version: string): string {
	const match = /^(\d+)\.(\d+)\.\d+/.exec(version);
	if (!match) throw new Error(`not a version: "${version}"`);
	return match[1] === '0' ? `0.${match[2]}` : match[1]!;
}

function compare(a: string, b: string): number {
	const [x, y] = [a, b].map((v) => v.split(/[.+]/).map(Number)) as [number[], number[]];
	return x[0]! - y[0]! || x[1]! - y[1]! || x[2]! - y[2]!;
}

/** The lowest version a requirement allows: `^1.2`, `~1.2.3`, `=1.2.3`, `>=1.2` or `1`. Missing numbers are zero. */
export function lowest(requirement: string): string {
	const match = /^(?:[\^~=]|>=)?\s*(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:-[0-9A-Za-z.-]+)?$/.exec(
		requirement.trim()
	);
	if (!match) throw new Error(`cannot read the version requirement "${requirement}"`);
	return `${match[1]}.${match[2] ?? 0}.${match[3] ?? 0}`;
}

/** The parts of `cargo metadata --no-deps` read here. */
export interface CargoMetadata {
	packages: { name: string; dependencies: { name: string; req: string; source: string | null }[] }[];
}

/** One entry per package and major version. */
function merge(all: Direct[]): Direct[] {
	const out = new Map<string, Direct>();
	for (const d of all) {
		const key = `${d.registry} ${d.name} ${major(d.version)}`;
		const known = out.get(key);
		if (!known) out.set(key, d);
		else known.manifests = [...new Set([...known.manifests, ...d.manifests])];
	}
	return [...out.values()];
}

/** The crates.io packages that the workspace's crates depend on, for building and testing too. */
export function directCrates(meta: CargoMetadata): Direct[] {
	return merge(
		meta.packages.flatMap((p) =>
			p.dependencies
				.filter((d) => d.source !== null)
				.map((d) => ({
					registry: 'crates.io' as const,
					name: d.name,
					version: lowest(d.req),
					manifests: [p.name]
				}))
		)
	);
}

/** The npm packages in the `package.json` files given as path and text. */
export function directNpm(manifests: { path: string; text: string }[]): Direct[] {
	return merge(
		manifests.flatMap(({ path, text }) => {
			const json = JSON.parse(text) as Record<
				'dependencies' | 'devDependencies' | 'optionalDependencies',
				Record<string, string> | undefined
			>;
			return Object.entries({ ...json.dependencies, ...json.devDependencies, ...json.optionalDependencies })
				.filter(([, range]) => !range.startsWith('workspace:'))
				.map(([name, range]) => ({
					registry: 'npm' as const,
					name,
					version: lowest(range),
					manifests: [path]
				}));
		})
	);
}

/** The first release of each later major version, oldest version first. Prereleases do not count. */
export function laterMajors(current: string, available: string[]): string[] {
	const first = new Map<string, string>();
	const stable = available.filter((v) => /^\d+\.\d+\.\d+(?:\+.*)?$/.test(v)).sort(compare);
	for (const v of stable) {
		if (compare(v, current) > 0 && major(v) !== major(current) && !first.has(major(v)))
			first.set(major(v), v);
	}
	return [...first.values()];
}

/** A dependency with the first releases of the major versions after it. */
export interface Checked extends Direct {
	later: { version: string; published: Date }[];
}

export interface Verdict {
	problems: string[];
	/** Dependencies that an exception keeps from being a problem. */
	excused: string[];
}

/**
 * A dependency is too far behind when a second later major version came out more than 90 days ago. The date is the
 * second-oldest of the later majors' first releases, because that release made it two behind.
 */
export function verdict(checked: Checked[], exceptions: Exception[], now: Date): Verdict {
	const problems: string[] = [];
	const excused: string[] = [];
	const used = new Set<Exception>();
	for (const d of checked) {
		const second = d.later.toSorted((a, b) => a.published.getTime() - b.published.getTime())[1];
		if (!second) continue;
		const days = Math.floor((now.getTime() - second.published.getTime()) / DAY_MS);
		if (days <= MAX_DAYS) continue;
		const exception = exceptions.find((e) => e.registry === d.registry && e.name === d.name);
		if (exception) {
			used.add(exception);
			excused.push(`${d.registry} ${d.name} ${major(d.version)}: ${exception.reason} ${exception.issue}`);
			continue;
		}
		problems.push(
			`${d.registry} ${d.name} is at ${major(d.version)} (${d.manifests.join(', ')}), ${d.later.length} major ` +
				`versions behind; ${second.version} made it two behind ${days} days ago`
		);
	}
	for (const e of exceptions) {
		if (!ISSUE.test(e.issue)) problems.push(`the exception for ${e.name} names no issue of this repository`);
		if (!used.has(e)) problems.push(`the exception for ${e.name} is no longer needed; remove it`);
	}
	return { problems, excused };
}
