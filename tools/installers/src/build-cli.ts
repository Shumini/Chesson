// `pnpm build [--target <triple>] [<option of tauri build> …]`: builds the installers for this system, with Stockfish
// and the list of licences in them. `universal-apple-darwin` makes the Mac app for both kinds of processors.
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';

const root = resolve(import.meta.dirname, '../../..');
const { values } = parseArgs({ options: { target: { type: 'string' } }, strict: false });
const target = typeof values.target === 'string' ? ['--target', values.target] : [];

const node = (script: string, args: string[]) =>
	execFileSync(process.execPath, [script, ...args], { cwd: root, stdio: 'inherit' });

node('tools/engine/src/fetch-cli.ts', target);
node('tools/supply-chain/src/notices-cli.ts', target);
// Tauri's own program, because pnpm can only be started through a shell on Windows.
execFileSync(
	process.execPath,
	[
		resolve(root, 'apps/ui/node_modules/@tauri-apps/cli/tauri.js'),
		'build',
		'--config',
		'tauri.bundle.conf.json',
		...process.argv.slice(2)
	],
	{ cwd: resolve(root, 'apps/desktop'), stdio: 'inherit' }
);
