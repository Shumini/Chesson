// `node try-update-cli.ts <folder for pictures>`: shows that an installed app replaces itself with an update. It builds
// this version and the next one, signs that with a key made for this, installs the first, and lets it update itself.
// It changes files of the repository and installs the app, so it only runs in CI, whose computers are thrown away.
// Verifies: FR-LIC-05, UF-15
import { execFileSync } from 'node:child_process';
import {
	cpSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	realpathSync,
	renameSync,
	rmSync,
	writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { openOnce, openUpdated } from './open.ts';

const PROGRAM = 'chesson-desktop';
const root = resolve(import.meta.dirname, '../../..');
const configuration = join(root, 'apps/desktop/tauri.conf.json');

const [pictures] = process.argv.slice(2).map((path) => resolve(path));
if (pictures === undefined) {
	console.error('Usage: node try-update-cli.ts <folder for pictures>');
	process.exit(2);
}
if (process.env.CI !== 'true') {
	console.error('This changes the repository and installs the app, so it only runs in CI.');
	process.exit(1);
}
mkdirSync(pictures, { recursive: true });
// The app doesn't update itself where it was opened through a link, and the temporary folder of a Mac is behind one.
const work = realpathSync(mkdtempSync(join(tmpdir(), 'update-')));

const run = (program: string, args: string[], env: NodeJS.ProcessEnv = {}) =>
	execFileSync(program, args, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } });

/** Replaces the only place in a file that matches. */
function change(file: string, before: RegExp, after: string): void {
	const path = join(root, file);
	const text = readFileSync(path, 'utf8');
	if (!before.test(text)) throw new Error(`${file} has no ${before}`);
	writeFileSync(
		path,
		text.replace(before, () => after)
	);
}

/** The packages that this can try on each system. The others need a password that nobody can type here. */
const { bundle, folder, end, target } = (() => {
	const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
	switch (process.platform) {
		case 'win32':
			return {
				bundle: 'nsis',
				folder: 'nsis',
				end: arch === 'x86_64' ? '_x64-setup.exe' : '_arm64-setup.exe',
				target: `windows-${arch}-nsis`
			};
		case 'darwin':
			return { bundle: 'app', folder: 'macos', end: '.app', target: `darwin-${arch}-app` };
		default:
			return {
				bundle: 'appimage',
				folder: 'appimage',
				end: arch === 'x86_64' ? '_amd64.AppImage' : '_aarch64.AppImage',
				target: `linux-${arch}-appimage`
			};
	}
})();

/** Builds the app and puts the package into a folder. A debug build is made faster and updates itself the same way. */
function build(into: string): string {
	const from = join(root, 'target/debug/bundle', folder);
	// Still has the package of the version before.
	rmSync(from, { recursive: true, force: true });
	run(process.execPath, ['tools/installers/src/build-cli.ts', '--debug', '--bundles', bundle]);
	const name = readdirSync(from).find((file) => file.endsWith(end));
	if (name === undefined) throw new Error(`no *${end} in ${from}`);
	mkdirSync(into, { recursive: true });
	const file = join(into, name);
	if (process.platform === 'darwin') run('cp', ['-R', join(from, name), file]);
	else cpSync(join(from, name), file);
	return file;
}

const { identifier, productName, version } = JSON.parse(readFileSync(configuration, 'utf8')) as {
	identifier: string;
	productName: string;
	version: string;
};
const [major, minor, patch] = version.split('.');
const next = `${major}.${minor}.${Number(patch) + 1}`;

// A key like the real one.
const key = join(work, 'key');
run(process.execPath, [
	'apps/ui/node_modules/@tauri-apps/cli/tauri.js',
	'signer',
	'generate',
	'--ci',
	'--password',
	'password',
	'--write-keys',
	key
]);
const publicKey = readFileSync(`${key}.pub`, 'utf8').trim();
change('apps/desktop/tauri.conf.json', /"pubkey": "[^"]*"/, `"pubkey": "${publicKey}"`);

const before = build(join(work, 'before'));
change('apps/desktop/tauri.conf.json', /"version": "[^"]*"/, `"version": "${next}"`);
change('Cargo.toml', /^version = "[^"]*"/m, `version = "${next}"`);
run('cargo', ['update', '--workspace']);
const after = build(join(work, 'release'));

// The release, signed as a real one. The packages for other systems are only names.
const release = dirname(after);
if (process.platform === 'darwin') {
	const archive = join(release, `${productName}_${next}_universal.app.tar.gz`);
	run('tar', ['-czf', archive, '-C', release, basename(after)], { COPYFILE_DISABLE: '1' });
	renameSync(after, join(work, 'after.app'));
}
for (const kind of [
	'_x64-setup.exe',
	'_arm64-setup.exe',
	'_x64_en-US.msi',
	'_arm64_en-US.msi',
	'_universal.app.tar.gz',
	'_amd64.AppImage',
	'_aarch64.AppImage',
	'_amd64.deb',
	'_arm64.deb',
	'-1.x86_64.rpm',
	'-1.aarch64.rpm'
]) {
	const file = join(release, `${productName}_${next}${kind}`);
	if (!existsSync(file)) writeFileSync(file, kind);
}
run('cargo', ['run', '-p', 'chesson-release', '--bin', 'sign-updates', '--', release, next], {
	TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, 'utf8').trim(),
	TAURI_SIGNING_PRIVATE_KEY_PASSWORD: 'password'
});

// The version before, as a player has it.
let program: string;
switch (process.platform) {
	case 'win32':
		run(before, ['/S']);
		program = join(process.env.LOCALAPPDATA!, productName, `${PROGRAM}.exe`);
		break;
	case 'darwin':
		program = join(before, 'Contents/MacOS', PROGRAM);
		break;
	default:
		program = before;
}
const home = mkdtempSync(join(tmpdir(), 'home-'));
const library = await openOnce([program], { identifier, home, picture: join(pictures, 'before.png') });
run('cargo', [
	'run',
	'-p',
	'chesson-updates',
	'--features',
	'testing',
	'--example',
	'bring_update',
	'--',
	release,
	join(dirname(library), 'updates'),
	target,
	version,
	publicKey
]);
await openUpdated([program], {
	identifier,
	home,
	picture: join(pictures, 'after.png'),
	versions: [version, next]
});
