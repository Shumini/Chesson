// `node try-cli.ts <folder with the installers> <folder for pictures>`: installs the app from each kind of
// installer for one user, opens it once, and removes it again. It is for the computers of CI, which are thrown away.
// Verifies: NFR-FLEX-01, NFR-FLEX-02, FR-APP-17
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { tryMenuBar, type Texts } from './menu-bar.ts';
import { openOnce } from './open.ts';

const PROGRAM = 'chesson-desktop';

const [installers, pictures] = process.argv.slice(2).map((path) => resolve(path));
if (installers === undefined || pictures === undefined) {
	console.error('Usage: node try-cli.ts <folder with the installers> <folder for pictures>');
	process.exit(2);
}
if (process.env.CI !== 'true') {
	console.error('This installs the app on this computer and removes it, so it only runs in CI.');
	process.exit(1);
}
mkdirSync(pictures, { recursive: true });

const root = resolve(import.meta.dirname, '../../..');
const { identifier, productName } = JSON.parse(
	readFileSync(join(root, 'apps/desktop/tauri.conf.json'), 'utf8')
) as { identifier: string; productName: string };

const texts = JSON.parse(readFileSync(join(root, 'apps/ui/messages/en.json'), 'utf8')) as Texts;

const run = (program: string, ...args: string[]) => execFileSync(program, args, { stdio: 'inherit' });
const open = (name: string, ...command: [string, ...string[]]) =>
	openOnce(command, {
		identifier,
		home: mkdtempSync(join(tmpdir(), `${name}-`)),
		picture: join(pictures, `${name}.png`),
		...(process.platform === 'darwin' && { look: (pid: number) => tryMenuBar(pid, productName, texts) })
	});

/** The only file whose name ends like this. `undefined` if there is none. */
function installer(end: string): string | undefined {
	const files = readdirSync(installers!).filter((name) => name.endsWith(end));
	if (files.length > 1) throw new Error(`more than one file is called *${end}`);
	return files[0] && join(installers!, files[0]);
}

/** Tries the installer whose name ends like this, if this folder has one. */
async function each(end: string, attempt: (file: string) => Promise<void>): Promise<boolean> {
	const file = installer(end);
	if (file) await attempt(file);
	return file !== undefined;
}

function expectKept(library: string): void {
	if (!existsSync(library)) throw new Error('removing the app removed the library too');
}

const tried = [
	await each('.AppImage', async (file) => {
		await open('appimage', file);
	}),
	await each('.deb', async (file) => {
		// Only where the system uses them.
		if (!existsSync('/usr/bin/apt-get')) return;
		run('apt-get', 'install', '--yes', file);
		const library = await open('deb', `/usr/bin/${PROGRAM}`);
		run(
			'apt-get',
			'remove',
			'--yes',
			execFileSync('dpkg-deb', ['--field', file, 'Package'], { encoding: 'utf8' }).trim()
		);
		expectKept(library);
	}),
	await each('.rpm', async (file) => {
		if (!existsSync('/usr/bin/dnf')) return;
		run('dnf', 'install', '--assumeyes', file);
		const library = await open('rpm', `/usr/bin/${PROGRAM}`);
		run(
			'dnf',
			'remove',
			'--assumeyes',
			execFileSync('rpm', ['--query', '--queryformat', '%{NAME}', '--package', file], { encoding: 'utf8' })
		);
		expectKept(library);
	}),
	await each('-setup.exe', async (file) => {
		run(file, '/S');
		// For this user alone, so it asks nobody for an administrator's password.
		const folder = join(process.env.LOCALAPPDATA!, productName);
		const library = await open('setup', join(folder, `${PROGRAM}.exe`));
		run(join(folder, 'uninstall.exe'), '/S');
		// It goes on in the background after this.
		for (let wait = 0; existsSync(join(folder, `${PROGRAM}.exe`)); wait += 1) {
			if (wait > 60) throw new Error('the app is still installed');
			await sleep(1000);
		}
		expectKept(library);
	}),
	await each('.dmg', async (file) => {
		const folder = mkdtempSync(join(tmpdir(), 'dmg-'));
		run('hdiutil', 'attach', file, '-nobrowse', '-readonly', '-mountpoint', folder);
		const app = join(mkdtempSync(join(tmpdir(), 'app-')), `${productName}.app`);
		run('cp', '-R', join(folder, `${productName}.app`), app);
		run('hdiutil', 'detach', folder);
		const program = join(app, 'Contents/MacOS', PROGRAM);
		for (const processor of ['arm64', 'x86_64']) {
			await open(`dmg-${processor}`, 'arch', `-${processor}`, program);
		}
	})
];
if (!tried.includes(true)) throw new Error(`no installer in ${installers}`);
