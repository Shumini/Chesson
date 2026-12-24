/** A position in words, for those who can't see the board (FR-ACC-04). */

import { joined, listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import { piecesFromFen, RANKS, sideToMove, type Color, type Piece, type Role, type Square } from './fen.ts';

/** The kinds of pieces in the order in which players name them. */
const ROLES: readonly Role[] = ['K', 'Q', 'R', 'B', 'N', 'P'];
const COLORS: readonly Color[] = ['w', 'b'];

/** One sentence for each side: `White: king on g1, rooks on a1 and f1.` White comes first. */
export function describeByPiece(fen: string): string[] {
	const pieces = byFile(fen);
	return COLORS.flatMap((color) => {
		const kinds = ROLES.flatMap((role) => {
			const squares = pieces
				.filter(([, piece]) => piece.color === color && piece.role === role)
				.map(([square]) => square);
			const count = squares.length;
			return count === 0 ? [] : [m.describe_pieces({ role, count, squares: listed(squares) })];
		});
		if (kinds.length === 0) return [];
		const words = { pieces: joined(kinds) };
		return [color === 'w' ? m.describe_white(words) : m.describe_black(words)];
	});
}

/** One sentence for each rank on which a side has pieces, from that side's own first rank on. White comes first. */
export function describeByRank(fen: string): string[] {
	const pieces = byFile(fen);
	return COLORS.flatMap((color) =>
		(color === 'w' ? [...RANKS].reverse() : [...RANKS]).flatMap((rank) => {
			const here = pieces.filter(([square, piece]) => piece.color === color && square[1] === String(rank));
			if (here.length === 0) return [];
			const names = here.map(([square, { role }]) => m.describe_pieces({ role, count: 1, squares: square }));
			const words = { rank, pieces: joined(names) };
			return [color === 'w' ? m.describe_white_rank(words) : m.describe_black_rank(words)];
		})
	);
}

/** `White to move.` */
export const describeTurn = (fen: string): string =>
	sideToMove(fen) === 'w' ? m.analysis_white_to_move() : m.analysis_black_to_move();

/** The pieces from a1 to h8. */
const byFile = (fen: string): [Square, Piece][] =>
	[...piecesFromFen(fen)].sort(([a], [b]) => (a < b ? -1 : 1));
