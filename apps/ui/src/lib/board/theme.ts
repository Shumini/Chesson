// The board's look: board themes (FR-UI-01), piece sets and palettes (FR-UI-05), and the square tone each
// piece stands on, which picks the tint of its cast shadow. Colours live in src/app.css and the piece CSS.
import type { Color } from '#lib/chess/fen.ts';
import type { PromotionRole } from '#lib/board/moves.ts';

/** Board themes, in the order a settings screen lists them. Diagram is for exports only (FR-UI-10). */
export const BOARD_THEMES = ['tournament', 'maple', 'lagoon', 'heather', 'stone', 'contrast'] as const;
export type BoardTheme = (typeof BOARD_THEMES)[number];
export const DEFAULT_BOARD_THEME: BoardTheme = 'tournament';

export const PIECE_SETS = ['chesson-regular', 'cburnett'] as const;
export type PieceSet = (typeof PIECE_SETS)[number];
export const DEFAULT_PIECE_SET: PieceSet = 'chesson-regular';

/** Colours of the Chesson Regular pieces. */
export const PIECE_PALETTES = ['ivory-walnut', 'pearl-graphite', 'cream-burgundy'] as const;
export type PiecePalette = (typeof PIECE_PALETTES)[number];
export const DEFAULT_PALETTE: PiecePalette = 'ivory-walnut';

export const BOARD_THEME_NAMES: Record<BoardTheme, string> = {
	tournament: 'Tournament',
	maple: 'Maple',
	lagoon: 'Lagoon',
	heather: 'Heather',
	stone: 'Stone',
	contrast: 'High contrast'
};

export const PALETTE_NAMES: Record<PiecePalette, string> = {
	'ivory-walnut': 'Ivory and walnut',
	'pearl-graphite': 'Pearl and graphite',
	'cream-burgundy': 'Cream and burgundy'
};

export type PieceRole = PromotionRole | 'p' | 'k';

const ROLE_FILES: Record<PieceRole, string> = {
	p: 'pawn',
	n: 'knight',
	b: 'bishop',
	r: 'rook',
	q: 'queen',
	k: 'king'
};

/** The image of one piece, as the board draws it (without its cast shadow). */
export function pieceImage(set: PieceSet, palette: PiecePalette, color: Color, role: PieceRole): string {
	if (set === 'cburnett') return `/pieces/cburnett/${color}${role.toUpperCase()}.svg`;
	return `/pieces/chesson-regular/${palette}/${color === 'w' ? 'white' : 'black'}-${ROLE_FILES[role]}.svg`;
}

/** Whether a square (such as "e4") is light or dark: a1 is dark. */
export function squareTone(square: string): 'light' | 'dark' {
	const file = square.charCodeAt(0) - 'a'.charCodeAt(0);
	const rank = Number(square.slice(1)) - 1;
	return (file + rank) % 2 === 0 ? 'dark' : 'light';
}

/** Chessground's piece element: it keeps the square it stands on in `cgKey` (`PieceNode` in its types). */
interface PieceElement extends HTMLElement {
	cgKey?: string;
}

function markTones(root: Element) {
	for (const piece of root.querySelectorAll<PieceElement>('cg-board piece')) {
		const tone = piece.cgKey ? squareTone(piece.cgKey) : undefined;
		if (tone && piece.dataset['tone'] !== tone) piece.dataset['tone'] = tone;
	}
}

/**
 * Keeps `data-tone` on every piece under chessground's root element equal to the tone of the square the
 * piece stands on, so its cast shadow takes that square's tint (FR-UI-05). Chessground adds, reuses and
 * moves piece elements itself, and rebuilds its whole board when it is flipped, so this watches the root
 * (the element chessground was created on) for new boards, new pieces and moves (each move rewrites the
 * piece's transform). Returns a function that stops watching.
 */
export function trackSquareTones(root: Element): () => void {
	markTones(root);
	const observer = new MutationObserver(() => markTones(root));
	observer.observe(root, { childList: true, subtree: true, attributeFilter: ['style', 'class'] });
	return () => observer.disconnect();
}
