/**
 * How the player left the app, for the next start (FR-APP-11): the divider beside the board and the last screen. The
 * webview keeps it, not the library, because it belongs to this computer's screen. It is there before the first
 * screen is drawn, so nothing jumps. The window's own size and place are kept in Rust.
 */

const PANEL = 'chesson.panel-width';
const SCREEN = 'chesson.screen';

function readPanel(): number | null {
	const width = Number(localStorage.getItem(PANEL) ?? NaN);
	return Number.isFinite(width) && width > 0 ? width : null;
}

class Remembered {
	#panel = $state(readPanel());

	/** The width in px that the player gave the panel, or `null` for the one that leaves the board its full size. */
	get panel(): number | null {
		return this.#panel;
	}

	set panel(width: number | null) {
		this.#panel = width;
		if (width === null) localStorage.removeItem(PANEL);
		else localStorage.setItem(PANEL, String(width));
	}

	/** The path of the screen that was open last. */
	get screen(): string | null {
		return localStorage.getItem(SCREEN);
	}

	set screen(path: string) {
		localStorage.setItem(SCREEN, path);
	}
}

export const remembered = new Remembered();
