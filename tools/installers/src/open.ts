// Opens an installed app once, as a player's first start.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const LONGEST_MS = 120_000;
/** Long enough to draw the page, and for an error right after it to get into the log. */
const LOOK_MS = 5_000;

/** Where a copy of the app keeps everything, below a home folder of its own where the system allows that. */
interface Folders {
	env: NodeJS.ProcessEnv;
	library: string;
	log: string;
}

function folders(identifier: string, home: string): Folders {
	switch (process.platform) {
		case 'darwin':
			return {
				env: { HOME: home },
				library: join(home, 'Library/Application Support', identifier, 'library.sqlite'),
				log: join(home, 'Library/Logs', identifier, 'chesson.log')
			};
		case 'win32': {
			// Windows doesn't ask the environment where they are.
			const data = join(process.env.LOCALAPPDATA ?? join(homedir(), 'AppData/Local'), identifier);
			return { env: {}, library: join(data, 'library.sqlite'), log: join(data, 'logs/chesson.log') };
		}
		default: {
			const data = join(home, identifier);
			return {
				env: { XDG_DATA_HOME: home },
				library: join(data, 'library.sqlite'),
				log: join(data, 'logs/chesson.log')
			};
		}
	}
}

const WINDOWS_PICTURE = `
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
$picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
[System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
$picture.Save($env:PICTURE)`;

/** Puts what is on the screen into a file. */
function takePicture(file: string): void {
	const [program, ...args] =
		process.platform === 'darwin'
			? ['screencapture', '-x', file]
			: process.platform === 'win32'
				? ['powershell', '-NoProfile', '-Command', WINDOWS_PICTURE]
				: ['import', '-window', 'root', file];
	execFileSync(program!, args, { stdio: 'inherit', env: { ...process.env, PICTURE: file } });
}

/**
 * Opens a program of the app in an empty home folder, waits until its window shows the page and the library is there,
 * takes a picture of the screen and closes it. Gives the path of the library.
 */
export async function openOnce(
	[program, ...args]: [string, ...string[]],
	{ identifier, home, picture }: { identifier: string; home: string; picture: string }
): Promise<string> {
	const { env, library, log } = folders(identifier, home);
	if (existsSync(library) || existsSync(log)) throw new Error(`the app was used before: ${library}`);

	const isWindows = process.platform === 'win32';
	const started = Date.now();
	// An AppImage starts the app as another program, so both get a group of their own that ends together.
	const app = spawn(program, args, {
		env: { ...process.env, ...env },
		stdio: 'inherit',
		detached: !isWindows
	});
	let ended: string | undefined;
	app.once('error', (error) => (ended = error.message));
	app.once('exit', (code, signal) => (ended = `it ended with ${code ?? signal}`));

	const text = () => (existsSync(log) ? readFileSync(log, 'utf8') : '');
	const isOpen = () => text().includes('the window shows its page') && existsSync(library);
	try {
		while (!isOpen()) {
			if (ended !== undefined) throw new Error(`${program} doesn't open: ${ended}`);
			if (Date.now() - started > LONGEST_MS) throw new Error(`${program} doesn't open`);
			await sleep(200);
		}
		const seconds = ((Date.now() - started) / 1000).toFixed(1);
		await sleep(LOOK_MS);
		takePicture(picture);
		if (ended !== undefined) throw new Error(`${program} doesn't stay open: ${ended}`);
		if (/^\S+ +ERROR /m.test(text())) throw new Error(`${program} has an error in its log`);
		console.log(`${program} opened after ${seconds} s`);
	} finally {
		console.log(text());
		if (ended === undefined && app.pid !== undefined) {
			if (isWindows) app.kill();
			else process.kill(-app.pid, 'SIGKILL');
		}
	}
	return library;
}
