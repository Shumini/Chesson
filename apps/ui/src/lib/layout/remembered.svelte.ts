/**
 * How the player left the app, for the next start (FR-APP-11): the divider beside the board, the last screen,
 * the last section of Settings and how the engine is shown. The webview keeps it, not the library, because it belongs to this computer's screen. It is there
 * before the first screen is drawn, so nothing jumps. The window's own size and place are kept in Rust.
 */

const PANEL = 'chesson.panel-width';
const SCREEN = 'chesson.screen';
const SETTINGS_SECTION = 'chesson.settings-section';
const ENGINE = 'chesson.engine';

/** How the Analyze screen shows the engine. */
export interface EngineView {
	on: boolean;
	/** From 1 to 5. */
	lines: number;
	/** Draw the first moves of the lines on the board. */
	arrows: boolean;
}

export const ENGINE_VIEW: EngineView = { on: true, lines: 3, arrows: true };

function readEngine(): EngineView {
	let saved: Partial<EngineView>;
	try {
		saved = Object(JSON.parse(localStorage.getItem(ENGINE) ?? '{}')) as Partial<EngineView>;
	} catch {
		saved = {};
	}
	const { on, lines, arrows } = { ...ENGINE_VIEW, ...saved };
	return {
		on: on !== false,
		lines: [1, 2, 3, 4, 5].includes(lines) ? lines : ENGINE_VIEW.lines,
		arrows: arrows !== false
	};
}

function readPanel(): number | null {
	const width = Number(localStorage.getItem(PANEL) ?? NaN);
	return Number.isFinite(width) && width > 0 ? width : null;
}

class Remembered {
	#panel = $state(readPanel());
	#engine = $state.raw(readEngine());
	#settingsSection = $state(localStorage.getItem(SETTINGS_SECTION));

	/** The width in px that the player gave the panel, or `null` for the one that leaves the board its full size. */
	get panel(): number | null {
		return this.#panel;
	}

	set panel(width: number | null) {
		this.#panel = width;
		if (width === null) localStorage.removeItem(PANEL);
		else localStorage.setItem(PANEL, String(width));
	}

	get engine(): EngineView {
		return this.#engine;
	}

	set engine(view: EngineView) {
		this.#engine = view;
		localStorage.setItem(ENGINE, JSON.stringify(view));
	}

	/** The path of the screen that was open last. */
	get screen(): string | null {
		return localStorage.getItem(SCREEN);
	}

	set screen(path: string) {
		localStorage.setItem(SCREEN, path);
	}

	/** The id of the section of Settings that was open last. */
	get settingsSection(): string | null {
		return this.#settingsSection;
	}

	set settingsSection(id: string) {
		this.#settingsSection = id;
		localStorage.setItem(SETTINGS_SECTION, id);
	}
}

export const remembered = new Remembered();
