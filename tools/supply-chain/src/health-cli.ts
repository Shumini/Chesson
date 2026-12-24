// `pnpm deps:health`: fails when a direct dependency has been two or more major versions behind for over 90 days and
// no exception names an issue that says why (NFR-MNT-07). It ends with 2 then, and with 1 when it could not find out.
// Dependencies of dependencies are not ours to update.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
	directCrates,
	directNpm,
	laterMajors,
	verdict,
	type CargoMetadata,
	type Exception
} from './dependency-health.ts';
import { availableVersions, inParallel, published } from './registry.ts';

const run = (command: string, args: string[], cwd?: string) =>
	execFileSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
const root = run('git', ['rev-parse', '--show-toplevel']).trim();
const read = (path: string) => readFileSync(join(root, path), 'utf8');

const meta = JSON.parse(
	run('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], root)
) as CargoMetadata;
const manifests = run('git', ['ls-files', 'package.json', '**/package.json'], root).trim().split('\n');
const direct = [...directCrates(meta), ...directNpm(manifests.map((path) => ({ path, text: read(path) })))];
const checked = await inParallel(direct, async (d) => ({
	...d,
	later: await Promise.all(
		laterMajors(d.version, await availableVersions(d.registry, d.name)).map((version) =>
			published({ registry: d.registry, name: d.name, version })
		)
	)
}));

const { exceptions } = JSON.parse(read('tools/supply-chain/health-exceptions.json')) as {
	exceptions: Exception[];
};
const { problems, excused } = verdict(checked, exceptions, new Date());
const behind = checked
	.filter((d) => d.later.length > 0)
	.map((d) => `${d.name} ${d.version} (${d.later.length})`);
console.log(`${direct.length} direct dependencies. Major versions behind: ${behind.join(', ') || 'none'}.`);
if (excused.length > 0) console.log(`Behind for a reason:\n  - ${excused.join('\n  - ')}`);
if (problems.length > 0) {
	console.error(`Dependencies behind for too long (${problems.length}):\n  - ${problems.join('\n  - ')}`);
	console.error(
		'Update them, or open an issue that says why not and name it in tools/supply-chain/health-exceptions.json; ' +
			'see docs/specs/supply-chain.md.'
	);
	process.exit(2);
}
console.log('None has been two or more behind for over 90 days without an issue.');
