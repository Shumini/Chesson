// The board's look: board themes (FR-UI-01), piece sets and palettes (FR-UI-05), and the square tone each
// piece stands on, which picks the tint of its cast shadow. Colours live in src/app.css and the piece CSS.
import { defaults } from '@lichess-org/chessground/state';
import type { Color } from '#lib/chess/fen.ts';
import type { PromotionRole } from '#lib/board/moves.ts';
import { m } from '#lib/paraglide/messages.js';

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
	tournament: m.board_theme_tournament(),
	maple: m.board_theme_maple(),
	lagoon: m.board_theme_lagoon(),
	heather: m.board_theme_heather(),
	stone: m.board_theme_stone(),
	contrast: m.board_theme_contrast()
};

export const PIECE_SET_NAMES: Record<PieceSet, string> = {
	'chesson-regular': m.board_pieces_chesson_regular(),
	cburnett: m.board_pieces_cburnett()
};

export const PALETTE_NAMES: Record<PiecePalette, string> = {
	'ivory-walnut': m.board_palette_ivory_walnut(),
	'pearl-graphite': m.board_palette_pearl_graphite(),
	'cream-burgundy': m.board_palette_cream_burgundy()
};

/** The look of an arrow or a circle: CSS colours, and the opacity of all of it. */
export interface Brush {
	color: string;
	edge: string;
	opacity: string;
}

/** The engine's arrows. All have one shape: the best move has a colour of its own, and so has a threat. */
export const BRUSHES = {
	best: {
		color: 'var(--board-arrow-best)',
		edge: 'var(--board-arrow-best-edge)',
		opacity: 'var(--board-arrow-opacity)'
	},
	threat: {
		color: 'var(--board-arrow-threat)',
		edge: 'var(--board-arrow-threat-edge)',
		opacity: 'var(--board-arrow-opacity)'
	},
	other: {
		color: 'var(--board-arrow-other)',
		edge: 'var(--board-arrow-other-edge)',
		opacity: 'var(--board-arrow-other-opacity)'
	}
} satisfies Record<string, Brush>;
const PLAYER_BRUSH = { edge: 'var(--board-arrow-edge)', opacity: 'var(--board-arrow-opacity)' };

/** The look of an arrow with this brush. The player's have the colours that chessground gives them. */
export function brushOf(name: string): Brush {
	if (Object.hasOwn(BRUSHES, name)) return BRUSHES[name as keyof typeof BRUSHES];
	const { green, ...others } = defaults().drawable.brushes;
	return { ...PLAYER_BRUSH, color: (others[name] ?? green).color };
}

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

/** The selector for the pieces on chessground's board (not its drag ghost's twin in `cg-auto-pieces`). */
export const BOARD_PIECES = 'cg-board > piece';

function markPiece(piece: PieceElement) {
	const tone = piece.cgKey ? squareTone(piece.cgKey) : undefined;
	if (tone && piece.dataset['tone'] !== tone) piece.dataset['tone'] = tone;
}

/** Marks `node` if it is a board piece, or every board piece inside it (a new or rebuilt board). */
function markWithin(node: Node) {
	if (!(node instanceof HTMLElement)) return;
	if (node.tagName === 'PIECE') {
		if (node.parentElement?.tagName === 'CG-BOARD') markPiece(node);
		return;
	}
	for (const piece of node.querySelectorAll<PieceElement>(BOARD_PIECES)) markPiece(piece);
}

/**
 * Keeps `data-tone` on every piece under chessground's root element equal to the tone of the square the
 * piece stands on, so its cast shadow takes that square's tint (FR-UI-05). Chessground adds, reuses and
 * moves piece elements itself, and rebuilds its whole board when it is flipped, so this watches the root
 * (the element chessground was created on) for new boards, new pieces and moves (each move rewrites the
 * piece's transform). Chessground rewrites a moving piece's style on every animation frame, so each
 * change marks only the nodes it names, never the whole board (NFR-PERF-03). Returns a function that
 * stops watching.
 */
export function trackSquareTones(root: Element): () => void {
	markWithin(root);
	const observer = new MutationObserver((records) => {
		for (const record of records) {
			if (record.type === 'attributes') markWithin(record.target);
			else for (const node of record.addedNodes) markWithin(node);
		}
	});
	observer.observe(root, { childList: true, subtree: true, attributeFilter: ['style', 'class'] });
	return () => observer.disconnect();
}

/**
 * The piece-move duration in milliseconds from the `--duration-piece` motion token on `element`
 * (FR-UI-07), or 0 when the token does not resolve (a page without app.css). Chessground turns animation
 * off for any duration under 70 ms, so a missing token means no animation rather than a broken one; in
 * development it also logs a warning.
 */
export function pieceDuration(element: Element): number {
	const raw = getComputedStyle(element).getPropertyValue('--duration-piece').trim();
	const match = /^(\d+(?:\.\d+)?)(ms|s)$/.exec(raw);
	if (!match) {
		if (import.meta.env.DEV)
			console.warn(`Chessboard: --duration-piece is "${raw}", so pieces will not animate.`);
		return 0;
	}
	return Number(match[1]) * (match[2] === 's' ? 1000 : 1);
}
