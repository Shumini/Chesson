/** Keyboard navigation for the board's accessible grid. Directions are in screen space. */
import { stepSquare, type Color, type Square } from '#lib/chess/fen.ts';

export interface NavigationKey {
	key: string;
	ctrlKey?: boolean;
	metaKey?: boolean;
}

/**
 * The square the keyboard cursor moves to for a key press, or null when the key is not a navigation key.
 * Arrows move one square, Home and End jump to the ends of the row, and with Ctrl (or Cmd) to the corners.
 */
export function navigateSquare(square: Square, event: NavigationKey, orientation: Color): Square | null {
	const corner = event.ctrlKey || event.metaKey;
	switch (event.key) {
		case 'ArrowLeft':
			return stepSquare(square, -1, 0, orientation);
		case 'ArrowRight':
			return stepSquare(square, 1, 0, orientation);
		case 'ArrowUp':
			return stepSquare(square, 0, -1, orientation);
		case 'ArrowDown':
			return stepSquare(square, 0, 1, orientation);
		case 'Home':
			return stepSquare(square, -7, corner ? -7 : 0, orientation);
		case 'End':
			return stepSquare(square, 7, corner ? 7 : 0, orientation);
		default:
			return null;
	}
}

/** Split squares in display order into the eight rows of the grid. */
export function toRows(squares: readonly Square[]): Square[][] {
	const rows: Square[][] = [];
	for (let i = 0; i < squares.length; i += 8) rows.push(squares.slice(i, i + 8));
	return rows;
}

/** The modifier state and key of a keydown on the analysis page. */
export interface ShortcutKey {
	key: string;
	ctrlKey: boolean;
	metaKey: boolean;
	altKey: boolean;
}

/** Where the keydown happened. */
export interface ShortcutContext {
	/** Focus is in a text field, which keeps its own keys. */
	inTextField: boolean;
	/** Focus is on the board or inside it. */
	onBoard: boolean;
}

export type PageShortcut = 'undo' | 'flip';

/**
 * Maps a keydown on the analysis page to its action. Ctrl/Cmd+Z undoes anywhere outside a text field.
 * The bare F key flips only while focus is on the board: a page-wide single-character shortcut fires
 * by accident for speech and screen-reader users (WCAG 2.1.4).
 */
export function pageShortcut(event: ShortcutKey, context: ShortcutContext): PageShortcut | undefined {
	if (context.inTextField) return undefined;
	const mod = event.ctrlKey || event.metaKey;
	if (mod && !event.altKey && event.key.toLowerCase() === 'z') return 'undo';
	if (!mod && !event.altKey && context.onBoard && event.key.toLowerCase() === 'f') return 'flip';
	return undefined;
}
