// Opens an installed app once, as a player's first start.
import { execFileSync, spawn, spawnSync } from 'node:child_process';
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

interface Opening {
	identifier: string;
	/** Everything of the app goes in here, except on Windows. */
	home: string;
	/** The file for a picture of the screen. */
	picture: string;
	/** Looks closer at the open app before the picture. It gets the number of the app's process. */
	look?: (pid: number) => void;
}

/** What the log says that the app got to its window. */
const HAS_PAGE = 'the window shows its page';

/**
 * Opens a program of the app for the first time, waits until its window shows the page and the library is there, takes
 * a picture of the screen and closes it. Gives the path of the library.
 */
export async function openOnce(command: [string, ...string[]], opening: Opening): Promise<string> {
	const { library, log } = folders(opening.identifier, opening.home);
	if (existsSync(library) || existsSync(log)) throw new Error(`the app was used before: ${library}`);
	await open(command, opening, (text) => text.includes(HAS_PAGE) && existsSync(library));
	return library;
}

/** Opens a program that has an update waiting, and waits until the new version shows its page. */
export async function openUpdated(
	command: [string, ...string[]],
	opening: Opening & { versions: [string, string] }
): Promise<void> {
	const [before, after] = opening.versions;
	await open(command, opening, (text) => {
		const start = text.lastIndexOf(`the app starts version="${after}"`);
		const since = start < 0 ? '' : text.slice(start);
		// It says so when it backs up the library.
		return since.includes(`version ${before} used the library before`) && since.includes(HAS_PAGE);
	});
}

async function open(
	command: [string, ...string[]],
	{ identifier, home, picture, look }: Opening,
	isOpen: (log: string) => boolean
): Promise<void> {
	const [first, ...args] = command;
	// The Mac's `arch` can stand before the app.
	const program = args.at(-1) ?? first;
	const { env, log } = folders(identifier, home);
	const isWindows = process.platform === 'win32';
	const started = Date.now();
	// The app may start another program: an AppImage does, and so does an update. They get a group that ends together.
	const app = spawn(first, args, {
		env: { ...process.env, ...env },
		stdio: 'inherit',
		detached: !isWindows
	});
	let failure: string | undefined;
	app.once('error', (error) => (failure = error.message));
	app.once('exit', (code, signal) => {
		// An update ends the app that installs it.
		if (code !== 0) failure = `it ended with ${code ?? signal}`;
	});

	const text = () => (existsSync(log) ? readFileSync(log, 'utf8') : '');
	try {
		while (!isOpen(text())) {
			if (failure !== undefined) throw new Error(`${program} doesn't open: ${failure}`);
			if (Date.now() - started > LONGEST_MS) throw new Error(`${program} doesn't open`);
			await sleep(200);
		}
		const seconds = ((Date.now() - started) / 1000).toFixed(1);
		await sleep(LOOK_MS);
		if (look) {
			look(app.pid!);
			await sleep(LOOK_MS / 5);
		}
		takePicture(picture);
		if (!isRunning(program, app.pid!)) throw new Error(`${program} doesn't stay open: ${failure}`);
		if (/^\S+ +ERROR /m.test(text())) throw new Error(`${program} has an error in its log`);
		console.log(`${program} opened after ${seconds} s`);
	} finally {
		console.log(text());
		if (app.pid !== undefined && isRunning(program, app.pid)) end(program, app.pid);
	}
}

const WINDOWS_NAME = 'chesson-desktop.exe';

/** Whether the app at this path, or the one that it started as its next version, still runs. */
function isRunning(program: string, pid: number): boolean {
	switch (process.platform) {
		case 'win32': {
			const found = execFileSync('tasklist', ['/FI', `IMAGENAME eq ${WINDOWS_NAME}`], { encoding: 'utf8' });
			return found.includes(WINDOWS_NAME);
		}
		case 'darwin':
			// The system starts the next version, so that it isn't in the group.
			return spawnSync('pgrep', ['-f', program]).status === 0;
		default:
			try {
				return process.kill(-pid, 0);
			} catch {
				return false;
			}
	}
}

function end(program: string, pid: number): void {
	switch (process.platform) {
		case 'win32':
			execFileSync('taskkill', ['/F', '/IM', WINDOWS_NAME]);
			break;
		case 'darwin':
			execFileSync('pkill', ['-KILL', '-f', program]);
			break;
		default:
			process.kill(-pid, 'SIGKILL');
	}
}
