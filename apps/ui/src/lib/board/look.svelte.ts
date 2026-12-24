/**
 * How boards look and take moves (FR-APP-09). Every board reads it, so a change shows at once. It belongs to this
 * computer's screen and mouse, so the webview keeps it, like the text size (`design/appearance.svelte.ts`).
 */

import {
	BOARD_THEMES,
	DEFAULT_BOARD_THEME,
	DEFAULT_PALETTE,
	DEFAULT_PIECE_SET,
	PIECE_PALETTES,
	PIECE_SETS,
	type BoardTheme,
	type PiecePalette,
	type PieceSet
} from './theme.ts';

/** How fast pieces glide. `app.css` has the durations of each. */
export const PIECE_SPEEDS = ['off', 'fast', 'normal', 'slow'] as const;
export type PieceSpeed = (typeof PIECE_SPEEDS)[number];

/** How a mouse or a finger moves pieces. The keyboard and the field for moves always work. */
export const MOVE_METHODS = ['both', 'drag', 'click'] as const;
export type MoveMethod = (typeof MOVE_METHODS)[number];

export interface BoardLook {
	theme: BoardTheme;
	pieceSet: PieceSet;
	/** Colours of the Chesson Regular pieces. */
	palette: PiecePalette;
	/** Letters and numbers at the edge. */
	coordinates: boolean;
	speed: PieceSpeed;
	moveMethod: MoveMethod;
}

export const DEFAULT_LOOK: BoardLook = {
	theme: DEFAULT_BOARD_THEME,
	pieceSet: DEFAULT_PIECE_SET,
	palette: DEFAULT_PALETTE,
	coordinates: true,
	speed: 'normal',
	moveMethod: 'both'
};

const KEY = 'chesson.board';

/** What was saved, as far as this version of the app knows it. */
function read(): BoardLook {
	let saved: Partial<Record<keyof BoardLook, unknown>>;
	try {
		saved = Object(JSON.parse(localStorage.getItem(KEY) ?? '{}')) as typeof saved;
	} catch {
		saved = {};
	}
	const oneOf = <T>(choices: readonly T[], value: unknown, otherwise: T) =>
		choices.includes(value as T) ? (value as T) : otherwise;
	return {
		theme: oneOf(BOARD_THEMES, saved.theme, DEFAULT_LOOK.theme),
		pieceSet: oneOf(PIECE_SETS, saved.pieceSet, DEFAULT_LOOK.pieceSet),
		palette: oneOf(PIECE_PALETTES, saved.palette, DEFAULT_LOOK.palette),
		coordinates: saved.coordinates !== false,
		speed: oneOf(PIECE_SPEEDS, saved.speed, DEFAULT_LOOK.speed),
		moveMethod: oneOf(MOVE_METHODS, saved.moveMethod, DEFAULT_LOOK.moveMethod)
	};
}

class Look {
	#current = $state.raw(read());

	get current(): BoardLook {
		return this.#current;
	}

	change = (change: Partial<BoardLook>): void => {
		this.#current = { ...this.#current, ...change };
		localStorage.setItem(KEY, JSON.stringify(this.#current));
	};
}

export const boardLook = new Look();
