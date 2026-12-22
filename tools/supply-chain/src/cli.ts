// `pnpm deps:age --base <git ref>`: fails when Cargo.lock or pnpm-lock.yaml gains a package version that is younger
// than the minimum release age (NFR-SEC-05). Cargo (`registry.global-min-publish-age`) and pnpm (`minimumReleaseAge`)
// already skip such versions when they resolve; this check holds the same line for every lockfile that reaches a
// pull request, however it was produced.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import {
	added,
	cargoExclude,
	cargoLockPackages,
	cargoMinAge,
	label,
	pnpmLockPackages,
	pnpmPolicy,
	sparseIndexPath,
	stricter,
	excluded,
	inexactExclusions,
	tooYoung,
	type Pkg,
	type Published
} from './release-age.ts';

const { values } = parseArgs({ options: { base: { type: 'string' } } });
if (!values.base) {
	console.error('Usage: pnpm deps:age --base <git ref>');
	process.exit(2);
}
const base = values.base;
const git = (args: string[]) =>
	execFileSync('git', args, {
		encoding: 'utf8',
		maxBuffer: 256 * 1024 * 1024,
		stdio: ['ignore', 'pipe', 'pipe']
	});
const root = git(['rev-parse', '--show-toplevel']).trim();
let baseCommit: string;
try {
	baseCommit = git(['rev-parse', '--verify', '--end-of-options', `${base}^{commit}`]).trim();
} catch {
	console.error(`No commit ${base} in this clone; fetch it first.`);
	process.exit(2);
}
/** A file as it is at the base commit; empty when the base has none. */
function atBase(path: string): string {
	const listed = git(['ls-tree', baseCommit, '--', path]);
	return listed.includes(`\t${path}\n`) ? git(['show', `${baseCommit}:${path}`]) : '';
}
const read = (path: string) => readFileSync(join(root, path), 'utf8');

const npmBase = pnpmLockPackages(atBase('pnpm-lock.yaml'));
const npmHead = pnpmLockPackages(read('pnpm-lock.yaml'));
const newVersions = [
	...added(cargoLockPackages(atBase('Cargo.lock')), cargoLockPackages(read('Cargo.lock'))),
	...added(npmBase.registry, npmHead.registry)
];
const newExotic = npmHead.exotic.filter((spec) => !npmBase.exotic.includes(spec));

// The limits come from the base commit as well as this change, so a change cannot lower them for itself. Its
// exclusions apply, because a fix that cannot wait arrives together with its exclusion.
const orZero = (age: () => number) => {
	try {
		return age();
	} catch {
		return 0;
	}
};
const policies = {
	'crates.io': stricter(
		{ minAgeMs: orZero(() => cargoMinAge(atBase('.cargo/config.toml'))), exclude: [] },
		{ minAgeMs: cargoMinAge(read('.cargo/config.toml')), exclude: cargoExclude(read('Cargo.toml')) }
	),
	npm: stricter(
		{ minAgeMs: orZero(() => pnpmPolicy(atBase('pnpm-workspace.yaml')).minAgeMs), exclude: [] },
		pnpmPolicy(read('pnpm-workspace.yaml'))
	)
};

const inexact = [
	...inexactExclusions(policies.npm.exclude).map(
		(e) => `${e} in minimumReleaseAgeExclude (pnpm-workspace.yaml)`
	),
	...inexactExclusions(policies['crates.io'].exclude).map(
		(e) => `${e} in [workspace.metadata.release-age] exclude (Cargo.toml)`
	)
];
if (inexact.length > 0) {
	console.error('Release-age exclusions must each name one exact version, such as serde@1.0.230:');
	console.error(`  - ${inexact.join('\n  - ')}`);
	console.error(
		'A bare name, a scope or a range would let every later version in early; see docs/specs/supply-chain.md.'
	);
	process.exit(1);
}
if (newExotic.length > 0) {
	console.error('npm packages from a tarball URL or a git repository, which no release age covers:');
	console.error(`  - ${newExotic.join('\n  - ')}`);
	console.error('Depend on a published npm version instead.');
	process.exit(1);
}
if (newVersions.length === 0) {
	console.log(`No dependency versions added since ${base}.`);
	process.exit(0);
}

const headers = { 'user-agent': 'chesson-release-age-check', accept: 'application/json' };
const documents = new Map<string, Promise<string>>();
/** One registry document per package name, fetched once. */
function document(url: string): Promise<string> {
	let doc = documents.get(url);
	if (!doc) {
		doc = fetch(url, { headers, signal: AbortSignal.timeout(60_000) }).then(async (res) => {
			if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
			return res.text();
		});
		documents.set(url, doc);
	}
	return doc;
}

async function published(p: Pkg): Promise<Published> {
	let time: string | undefined;
	if (p.registry === 'crates.io') {
		const lines = (await document(`https://index.crates.io/${sparseIndexPath(p.name)}`)).split('\n');
		const entry = lines
			.filter(Boolean)
			.map((line) => JSON.parse(line) as { vers: string; pubtime?: string })
			.find((v) => v.vers === p.version);
		time = entry?.pubtime;
		if (!time) {
			// Index entries written before crates.io added `pubtime` lack it; the API has every version's date.
			const api = `https://crates.io/api/v1/crates/${encodeURIComponent(p.name)}/${encodeURIComponent(p.version)}`;
			time = (JSON.parse(await document(api)) as { version?: { created_at?: string } }).version?.created_at;
		}
	} else {
		const doc = JSON.parse(await document(`https://registry.npmjs.org/${p.name.replace('/', '%2f')}`)) as {
			time?: Record<string, string>;
		};
		time = doc.time?.[p.version];
	}
	if (!time) throw new Error(`${p.registry} gives no publish time for ${label(p)}`);
	return { ...p, published: new Date(time) };
}

/** Looks the versions up a few at a time, to stay polite to the registries. */
async function lookUp(versions: Pkg[], parallel = 8): Promise<Published[]> {
	const out: Published[] = [];
	let next = 0;
	const worker = async () => {
		while (next < versions.length) {
			const i = next++;
			out[i] = await published(versions[i]!);
		}
	};
	await Promise.all(Array.from({ length: Math.min(parallel, versions.length) }, worker));
	return out;
}

const looked = await lookUp(newVersions);
const early = looked.filter((p) => excluded(p, policies[p.registry].exclude)).map(label);
if (early.length > 0) console.log(`Let in by an exclusion, whatever their age: ${early.join(', ')}.`);
const problems = tooYoung(looked, policies, new Date());
const names = newVersions.map(label).join(', ');
if (problems.length > 0) {
	console.error(`Dependency versions too new to adopt (${problems.length} of ${newVersions.length} added):`);
	console.error(`  - ${problems.join('\n  - ')}`);
	console.error(
		'Wait until they are old enough, or keep the previous version. A security fix that cannot wait goes in ' +
			'minimumReleaseAgeExclude (pnpm-workspace.yaml) or [workspace.metadata.release-age] exclude ' +
			'(Cargo.toml), with a comment that says why; see docs/specs/supply-chain.md.'
	);
	process.exit(1);
}
console.log(`All ${newVersions.length} added dependency versions are old enough: ${names}.`);
