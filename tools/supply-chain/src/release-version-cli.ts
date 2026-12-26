// `pnpm release:version [--tag <tag>]`: fails unless tauri.conf.json, the Cargo workspace and the UI's package.json
// carry the same major.minor.patch version, the app can say what is new in it and, with --tag, the tag is `v`
// followed by it. On success it prints
// `version=<version>`, the line the release workflow appends to $GITHUB_OUTPUT.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import {
	hasNews,
	inheritsWorkspaceVersion,
	jsonVersion,
	releaseProblems,
	tomlTableValue
} from './release-version.ts';

const { values } = parseArgs({ options: { tag: { type: 'string' } } });
const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
const read = (path: string) => readFileSync(join(root, path), 'utf8');

const appVersion = jsonVersion(read('apps/desktop/tauri.conf.json'));
const fields = [
	{ file: 'apps/desktop/tauri.conf.json', version: appVersion },
	{
		file: 'Cargo.toml [workspace.package]',
		version: tomlTableValue(read('Cargo.toml'), 'workspace.package', 'version')
	},
	{ file: 'apps/ui/package.json', version: jsonVersion(read('apps/ui/package.json')) }
];
const problems = releaseProblems(fields, values.tag);
// The app crate must not override the workspace version, or the binary reports another number.
if (!inheritsWorkspaceVersion(read('apps/desktop/Cargo.toml'))) {
	problems.push(
		'apps/desktop/Cargo.toml must take its version from the workspace (version.workspace = true)'
	);
}

if (appVersion !== undefined && !hasNews(read('apps/ui/src/lib/updates/news.ts'), appVersion)) {
	problems.push(`apps/ui/src/lib/updates/news.ts doesn't say what is new in ${appVersion}`);
}

if (problems.length > 0 || appVersion === undefined) {
	for (const problem of problems) console.error(`error: ${problem}`);
	process.exit(1);
}
console.log(`version=${appVersion}`);
