/**
 * How the player left the app, for the next start (FR-APP-11): the divider beside the board, the last screen, the last
 * section of Settings and how the engine is shown. The window's own size and place are kept in Rust.
 */

import { Choice, fieldsOf, oneOf } from '#lib/choices.svelte.ts';

/** How the Analyze screen shows the engine. */
export interface EngineView {
	on: boolean;
	/** From 1 to 5. */
	lines: number;
	/** Draw the first moves of the lines on the board. */
	arrows: boolean;
}

export const ENGINE_VIEW: EngineView = { on: true, lines: 3, arrows: true };

function readEngine(value: unknown): EngineView {
	const saved = fieldsOf<EngineView>(value);
	return {
		on: saved.on !== false,
		lines: oneOf([1, 2, 3, 4, 5], saved.lines, ENGINE_VIEW.lines),
		arrows: saved.arrows !== false
	};
}

const readText = (saved: unknown) => (typeof saved === 'string' ? saved : null);

class Remembered {
	#panel = new Choice('panelWidth', (saved) =>
		Number.isFinite(saved) && Number(saved) > 0 ? Number(saved) : null
	);
	#engine = new Choice('engineView', readEngine);
	#screen = new Choice('screen', readText);
	#settingsSection = new Choice('settingsSection', readText);

	/** The width in px that the player gave the panel, or `null` for the one that leaves the board its full size. */
	get panel(): number | null {
		return this.#panel.current;
	}

	set panel(width: number | null) {
		this.#panel.current = width;
	}

	get engine(): EngineView {
		return this.#engine.current;
	}

	set engine(view: EngineView) {
		this.#engine.current = view;
	}

	/** The path of the screen that was open last. */
	get screen(): string | null {
		return this.#screen.current;
	}

	set screen(path: string) {
		this.#screen.current = path;
	}

	/** The id of the section of Settings that was open last. */
	get settingsSection(): string | null {
		return this.#settingsSection.current;
	}

	set settingsSection(id: string) {
		this.#settingsSection.current = id;
	}
}

export const remembered = new Remembered();
