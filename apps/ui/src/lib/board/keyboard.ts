/** Keyboard navigation for the board's accessible grid. Directions are in screen space. */
import { stepSquare, type Color, type Square } from '#lib/chess/fen.ts';

export interface NavigationKey {
	key: string;
	ctrlKey?: boolean;
	metaKey?: boolean;
	shiftKey?: boolean;
}

/**
 * The square the keyboard cursor moves to for a key press, or null when the key is not a navigation key.
 * Arrows move one square, Home and End jump to the ends of the row, and with Ctrl (or Cmd) to the corners. The other
 * combinations are left to the player's own shortcuts.
 */
export function navigateSquare(square: Square, event: NavigationKey, orientation: Color): Square | null {
	const corner = event.ctrlKey || event.metaKey;
	if (event.shiftKey || (corner && event.key.startsWith('Arrow'))) return null;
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
