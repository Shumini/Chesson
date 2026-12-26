// A small client for the W3C WebDriver protocol (https://www.w3.org/TR/webdriver2/): only the commands these tests use.
import { setTimeout as pause } from 'node:timers/promises';

/** The key under which WebDriver sends a reference to an element. */
const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';

/** Keys that are not text, as WebDriver writes them. */
export const Key = {
	tab: '\uE004',
	enter: '\uE007',
	escape: '\uE00C',
	control: '\uE009',
	end: '\uE010',
	home: '\uE011',
	left: '\uE012',
	up: '\uE013',
	right: '\uE014',
	down: '\uE015'
} as const;

export class WebDriverError extends Error {
	/** Such as `stale element reference`. */
	readonly code: string;

	constructor(code: string, message: string) {
		super(`${code}: ${message}`);
		this.code = code;
	}
}

async function send(method: string, url: string, body?: unknown): Promise<unknown> {
	const response = await fetch(url, {
		method,
		...(body === undefined ? {} : { body: JSON.stringify(body) }),
		headers: { 'content-type': 'application/json' },
		signal: AbortSignal.timeout(60_000)
	});
	const { value } = (await response.json()) as { value: unknown };
	if (response.ok) return value;
	const { error, message } = value as { error: string; message: string };
	throw new WebDriverError(error, message);
}

/**
 * Asks again and again until there is an answer, for up to 10 seconds. An element that the page has replaced in the
 * meantime counts as no answer yet.
 */
export async function until<T>(
	what: string,
	ask: () => Promise<T | false | undefined>,
	seconds = 10
): Promise<T> {
	const deadline = Date.now() + seconds * 1000;
	for (;;) {
		try {
			const answer = await ask();
			if (answer !== false && answer !== undefined) return answer;
		} catch (e) {
			if (!(e instanceof WebDriverError) || e.code !== 'stale element reference') throw e;
		}
		if (Date.now() > deadline) throw new Error(`waited ${seconds} seconds for ${what}`);
		await pause(25);
	}
}

export class Element {
	readonly #url: string;
	readonly id: string;

	constructor(session: string, id: string) {
		this.id = id;
		this.#url = `${session}/element/${id}`;
	}

	/** The role that assistive technology sees. */
	async role(): Promise<string> {
		return (await send('GET', `${this.#url}/computedrole`)) as string;
	}

	/** The name that assistive technology reads. */
	async name(): Promise<string> {
		return ((await send('GET', `${this.#url}/computedlabel`)) as string).trim();
	}

	/** All its text, also what only screen readers get. */
	async text(): Promise<string> {
		return ((await this.property('textContent')) as string).replaceAll(/\s+/g, ' ').trim();
	}

	property(name: string): Promise<unknown> {
		return send('GET', `${this.#url}/property/${name}`);
	}

	async attribute(name: string): Promise<string | null> {
		return (await send('GET', `${this.#url}/attribute/${name}`)) as string | null;
	}

	/** Its height as it is drawn now, in pixels of the page. */
	async height(): Promise<number> {
		return ((await send('GET', `${this.#url}/rect`)) as { height: number }).height;
	}

	async click(): Promise<void> {
		await send('POST', `${this.#url}/click`, {});
	}

	/** Puts the focus on the element and types. */
	async type(text: string): Promise<void> {
		await send('POST', `${this.#url}/value`, { text });
	}
}

/** The app, as WebDriver sees it. */
export class Session {
	readonly #url: string;

	private constructor(url: string) {
		this.#url = url;
	}

	/** Starts the app. */
	static async start(driver: string, application: string): Promise<Session> {
		const { sessionId } = (await send('POST', `${driver}/session`, {
			capabilities: { alwaysMatch: { 'tauri:options': { application } } }
		})) as { sessionId: string };
		return new Session(`${driver}/session/${sessionId}`);
	}

	/** Closes the app. */
	async end(): Promise<void> {
		await send('DELETE', this.#url);
	}

	async find(xpath: string): Promise<Element[]> {
		const found = (await send('POST', `${this.#url}/elements`, { using: 'xpath', value: xpath })) as {
			[ELEMENT]: string;
		}[];
		return found.map((e) => new Element(this.#url, e[ELEMENT]));
	}

	/** The element that has the focus. */
	async focused(): Promise<Element> {
		const e = (await send('GET', `${this.#url}/element/active`)) as { [ELEMENT]: string };
		return new Element(this.#url, e[ELEMENT]);
	}

	/** Presses keys one after the other, wherever the focus is. */
	async press(...keys: string[]): Promise<void> {
		await this.#keys(
			keys.flatMap((value) => [
				{ type: 'keyDown', value },
				{ type: 'keyUp', value }
			])
		);
	}

	/** Presses a key while another is held. */
	async chord(held: string, key: string): Promise<void> {
		await this.#keys([
			{ type: 'keyDown', value: held },
			{ type: 'keyDown', value: key },
			{ type: 'keyUp', value: key },
			{ type: 'keyUp', value: held }
		]);
	}

	/**
	 * Moves the mouse to the middle of the element. The page says where that is, because WebDriver refuses to point at
	 * elements that let the mouse through, such as the squares that lie over the board for screen readers.
	 */
	async point(to: Element): Promise<void> {
		const [x, y] = (await send('POST', `${this.#url}/execute/sync`, {
			script:
				'const { x, y, width, height } = arguments[0].getBoundingClientRect();' +
				'return [Math.round(x + width / 2), Math.round(y + height / 2)];',
			args: [{ [ELEMENT]: to.id }]
		})) as [number, number];
		await this.#mouse([{ type: 'pointerMove', origin: 'viewport', x, y }]);
	}

	async mouseDown(): Promise<void> {
		await this.#mouse([{ type: 'pointerDown', button: 0 }]);
	}

	async mouseUp(): Promise<void> {
		await this.#mouse([{ type: 'pointerUp', button: 0 }]);
	}

	/** Runs a script in the page and waits for what it returns. Only to measure: a player can't do that. */
	async run<T>(script: string): Promise<T> {
		return (await send('POST', `${this.#url}/execute/sync`, { script, args: [] })) as T;
	}

	/** The window as a PNG image. */
	async screenshot(): Promise<Buffer> {
		return Buffer.from((await send('GET', `${this.#url}/screenshot`)) as string, 'base64');
	}

	async #keys(actions: object[]): Promise<void> {
		await send('POST', `${this.#url}/actions`, { actions: [{ type: 'key', id: 'keyboard', actions }] });
	}

	async #mouse(actions: object[]): Promise<void> {
		await send('POST', `${this.#url}/actions`, {
			actions: [{ type: 'pointer', id: 'mouse', parameters: { pointerType: 'mouse' }, actions }]
		});
	}
}
