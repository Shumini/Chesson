// Starts the real app with an empty profile of its own, and finds things in it the way a player does: by what they are
// called. The names come from the app's messages, so a new wording breaks nothing here.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, readFileSync } from 'node:fs';
import { cp, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer, type AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { Recorder } from './recorder.ts';
import { Key, Session, until, type Element } from './webdriver.ts';

const root = join(import.meta.dirname, '../../..');
const APP = process.env['CHESSON_APP'] ?? join(root, 'target/debug/chesson-desktop');
/** A small puzzle pack, as the app has it once it is installed. */
const PACKS = join(root, 'target/e2e/packs');
/** Where a failed test leaves a picture of the window. CI uploads this folder. */
const FAILURES = join(import.meta.dirname, '../failures');

type Message = string | { match: Record<string, string> }[];
const messages = JSON.parse(readFileSync(join(root, 'apps/ui/messages/en.json'), 'utf8')) as Record<
	string,
	Message
>;

const config = JSON.parse(readFileSync(join(root, 'apps/desktop/tauri.conf.json'), 'utf8')) as {
	productName: string;
	identifier: string;
};

/** A text of the app, with its placeholders filled in. */
export function message(key: string, values: Record<string, string> = {}): string {
	const text = messages[key];
	if (typeof text !== 'string') throw new Error(`no plain message ${key} in en.json`);
	return text.replaceAll(/\{(\w+)\}/g, (_, name: string) =>
		name === 'app' ? config.productName : (values[name] ?? '')
	);
}

/** What a square with a piece on it is called. The piece is a letter as in a FEN: `P` is a white pawn. */
export function occupied(square: string, piece: string): string {
	const role = piece.toUpperCase();
	const names = messages['piece_name'] as { match: Record<string, string> }[];
	const name = names[0]!.match[`color=${piece === role ? 'w' : 'b'}, role=${role}`]!;
	return message('speech_piece_on_square', { square, piece: name });
}

/** Where to look for an element of each role. WebDriver then says which role and name it really has. */
const CANDIDATES = {
	button: '//button',
	link: '//a',
	textbox: '//input | //textarea',
	combobox: '//input',
	checkbox: '//*[@role="checkbox"]',
	radio: '//*[@role="radio"]',
	switch: '//*[@role="switch"]',
	menuitem: '//*[@role="menuitem"]',
	menuitemradio: '//*[@role="menuitemradio"]',
	tab: '//*[@role="tab"]',
	grid: '//*[@role="grid"]'
};

export class App {
	readonly #open: () => Promise<Session>;
	#session: Session;
	/** The sites that the app has asked for. None of them has answered. */
	readonly asked: string[];

	private constructor(open: () => Promise<Session>, session: Session, asked: string[]) {
		this.#open = open;
		this.asked = asked;
		this.#session = session;
	}

	/** Starts the app. `open` starts it again with the same library and settings. */
	static async start(open: () => Promise<Session>, asked: string[]): Promise<App> {
		return new App(open, await open(), asked);
	}

	get session(): Session {
		return this.#session;
	}

	/** Closes the app and starts it again, as a player does the next day. `meanwhile` happens in between. */
	async restart(meanwhile?: () => Promise<void>): Promise<void> {
		await this.#session.end();
		await meanwhile?.();
		this.#session = await this.#open();
	}

	/**
	 * Clicks a button that has the app start again by itself, and waits until it has ended. WebDriver can't reach the
	 * one that comes next, so this starts one more with the same library.
	 */
	async clickToRestart(button: Element): Promise<void> {
		// The app may be gone before WebDriver has answered.
		const failure = await button.click().then(
			() => undefined,
			(e: unknown) => e
		);
		const ended = () =>
			this.session.find('//body').then(
				() => false,
				() => true
			);
		await until('the app to end', ended).catch((e: unknown) => {
			throw failure ?? e;
		});
		await this.#session.end().catch(() => {});
		this.#session = await this.#open();
	}

	/** Waits for the element with this role and name. */
	get(role: keyof typeof CANDIDATES, name: string, seconds?: number): Promise<Element> {
		const find = async () => {
			for (const element of await this.session.find(CANDIDATES[role])) {
				if ((await element.name()) === name && (await element.role()) === role) return element;
			}
			return undefined;
		};
		return until(`the ${role} "${name}"`, find, seconds);
	}

	/** Chooses from a menu that may still be opening, so WebDriver itself can't click there yet. */
	async choose(role: 'menuitem' | 'menuitemradio', name: string): Promise<void> {
		await this.session.point(await this.get(role, name));
		await this.session.mouseDown();
		await this.session.mouseUp();
	}

	/** Waits until something on the page has exactly this text. */
	async see(text: string): Promise<void> {
		await until(
			`the text "${text}"`,
			async () => (await this.session.find(`//*[normalize-space()=${JSON.stringify(text)}]`)).length > 0
		);
	}

	/** Skips the questions for a new player. */
	async skipFirstStart(): Promise<void> {
		await (await this.get('button', message('first_start_continue'))).click();
		for (const question of ['first_start_accounts', 'first_start_goals']) {
			await this.see(message(question));
			await (await this.get('button', message('first_start_skip'))).click();
		}
		await this.see(message('screen_today'));
	}

	async openBoard(): Promise<void> {
		await (await this.get('link', message('screen_analyze'))).click();
		await this.get('grid', message('board_label_white'));
	}

	/** Waits for a square of the board, which is called for example `e4, empty` or `e2, white pawn, selected`. */
	square(name: string): Promise<Element> {
		return until(`the square "${name}"`, async () => {
			const start = JSON.stringify(name);
			const [cell] = await this.session.find(
				`//*[@role="gridcell"][starts-with(normalize-space(), ${start})]`
			);
			return cell;
		});
	}

	/** Waits until the square can be moved to with the piece that is picked up. */
	target(square: string): Promise<Element> {
		return until(`${square} to be a legal move`, async () => {
			const cell = await this.square(`${square}, `);
			return (await cell.text()).endsWith(message('board_legal_move')) && cell;
		});
	}

	/** Clicks one square and then the other. */
	async clickMove(from: string, to: string): Promise<void> {
		await this.session.point(await this.square(`${from}, `));
		await this.session.mouseDown();
		await this.session.mouseUp();
		await this.session.point(await this.target(to));
		await this.session.mouseDown();
		await this.session.mouseUp();
	}

	async typeMove(move: string): Promise<void> {
		const field = await this.get('combobox', message('board_type_move'));
		await field.type(move + Key.enter);
	}

	/** Drags what is on one square to another, by its name, and lets go there. */
	async drag(from: string, to: string): Promise<void> {
		await this.session.point(await this.square(from));
		await this.session.mouseDown();
		await this.session.point(await this.square(to));
		await this.session.mouseUp();
	}

	/** Presses Tab until an element with this role has the focus, and with this name if there is one. */
	async tabTo(role: string, name?: string): Promise<void> {
		await until(`the focus on the ${role} "${name ?? ''}"`, async () => {
			const focused = await this.session.focused();
			if ((await focused.role()) === role && (name === undefined || (await focused.name()) === name)) {
				return true;
			}
			await this.session.press(Key.tab);
			return false;
		});
	}

	/** Waits until the moves of the game are these, such as `1. e4 e5`, or none for an empty text. */
	async moves(expected: string): Promise<void> {
		let last = '';
		await until(`the moves "${expected}"`, async () => {
			const rows = await this.session.find(
				`//ol[@aria-label=${JSON.stringify(message('analysis_moves'))}]/li`
			);
			last = (await Promise.all(rows.map((row) => row.text()))).join(' ');
			return last === expected;
		}).catch((e: unknown) => {
			throw new Error(`the moves are "${last}"`, { cause: e });
		});
	}
}

/** Two ports that nothing uses. */
async function freePorts(): Promise<[number, number]> {
	const servers = [createServer(), createServer()];
	const ports = await Promise.all(
		servers.map(
			(server) =>
				new Promise<number>((resolve) => {
					server.listen(0, '127.0.0.1', () => resolve((server.address() as AddressInfo).port));
				})
		)
	);
	await Promise.all(servers.map((server) => new Promise((resolve) => server.close(resolve))));
	return ports as [number, number];
}

interface Options {
	/** Whether a puzzle pack is installed. */
	puzzles?: boolean;
	/** Whether the test begins at the questions for a new player, and not after them. */
	firstStart?: boolean;
	/** The sites that the player has the app ask, such as `lichess.org:443`, besides the one for puzzles. */
	sites?: string[];
}

/** Where the app gets its puzzles when it has none, as the last question for a new player says. */
const PUZZLES = 'github.com:443';

/**
 * A test with an app of its own, which is thrown away afterwards. It starts with no settings and no library, and can't
 * reach the internet. It fails when the app asks for a site that the player didn't have it ask (NFR-PRIV-01).
 */
export function appTest(
	name: string,
	body: (app: App) => Promise<void>,
	{ puzzles = false, firstStart = false, sites = [] }: Options = {}
): void {
	void test(name, { timeout: 120_000 }, async () => {
		if (!existsSync(APP)) throw new Error(`${APP} is missing; \`pnpm e2e\` builds it`);
		const home = await mkdtemp(join(tmpdir(), 'chesson-e2e-'));
		const data = join(home, 'data');
		if (puzzles) await cp(PACKS, join(data, config.identifier, 'packs'), { recursive: true });
		const [port, nativePort] = await freePorts();
		const recorder = new Recorder();
		const proxy = await recorder.start();
		const driver = spawn('tauri-driver', ['--port', `${port}`, '--native-port', `${nativePort}`], {
			stdio: 'inherit',
			// A process group of its own, so that the app and the system's driver can be stopped with it.
			detached: true,
			env: {
				...process.env,
				// The app keeps everything below these folders, so the library of whoever runs this is never touched.
				HOME: home,
				XDG_DATA_HOME: data,
				XDG_CONFIG_HOME: join(home, 'config'),
				XDG_CACHE_HOME: join(home, 'cache'),
				// No message bus of a desktop either. On a computer without a desktop, such as the ones of CI, GTK waits at each
				// start of the app for a portal that never answers, for 30 seconds.
				DBUS_SESSION_BUS_ADDRESS: 'unix:path=/nonexistent',
				// So no test depends on a site or downloads anything. The web view goes this way too, but WebDriver doesn't.
				HTTP_PROXY: proxy,
				HTTPS_PROXY: proxy,
				ALL_PROXY: proxy,
				http_proxy: proxy,
				https_proxy: proxy,
				all_proxy: proxy,
				NO_PROXY: '127.0.0.1',
				no_proxy: '127.0.0.1'
			}
		});
		const failed = new Promise<never>((_, reject) => driver.once('error', reject));
		const url = `http://127.0.0.1:${port}`;
		try {
			await Promise.race([
				failed,
				until('tauri-driver', () =>
					fetch(`${url}/status`).then(
						({ ok }) => ok,
						() => false
					)
				)
			]);
			const app = await App.start(() => Session.start(url, APP), recorder.asked);
			try {
				if (!firstStart) await app.skipFirstStart();
				await body(app);
				const expected = puzzles ? sites : [PUZZLES, ...sites];
				const others = recorder.asked.filter((site) => !expected.includes(site));
				assert.deepEqual(others, [], 'the app asked for sites that the player did not mean it to');
			} catch (e) {
				await mkdir(FAILURES, { recursive: true });
				const picture = join(FAILURES, `${name.replaceAll(/\W+/g, '-')}.png`);
				await app.session.screenshot().then(
					(png) => writeFile(picture, png),
					// Why the test failed says more than that there is no window left.
					() => {}
				);
				throw e;
			} finally {
				await app.session.end();
			}
		} finally {
			if (driver.pid !== undefined) {
				const exited = once(driver, 'exit');
				process.kill(-driver.pid, 'SIGKILL');
				await exited;
			}
			recorder.stop();
			await rm(home, { recursive: true, force: true, maxRetries: 5 });
		}
	});
}
