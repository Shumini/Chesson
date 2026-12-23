/** Pure helpers for reading positions. The rules live in Rust; this only draws. */

import { m } from '#lib/paraglide/messages.js';

export type Color = 'w' | 'b';
export type Role = 'K' | 'Q' | 'R' | 'B' | 'N' | 'P';
export interface Piece {
	color: Color;
	role: Role;
}
export type Square = `${'a' | 'b' | 'c' | 'd' | 'e' | 'f' | 'g' | 'h'}${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8}`;

export const FILES = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'] as const;
export const RANKS = [8, 7, 6, 5, 4, 3, 2, 1] as const;

/** Map of occupied squares from the board part of a FEN. Invalid input yields an empty board. */
export function piecesFromFen(fen: string): Map<Square, Piece> {
	const pieces = new Map<Square, Piece>();
	const rows = fen.trim().split(/\s+/)[0]?.split('/') ?? [];
	if (rows.length !== 8) return pieces;
	rows.forEach((row, r) => {
		let file = 0;
		for (const ch of row) {
			if (/[1-8]/.test(ch)) {
				file += Number(ch);
				continue;
			}
			const role = ch.toUpperCase() as Role;
			if (!'KQRBNP'.includes(role) || file > 7) return;
			const square = `${FILES[file]}${RANKS[r]}` as Square;
			pieces.set(square, { color: ch === role ? 'w' : 'b', role });
			file += 1;
		}
	});
	return pieces;
}

/** The board part of a FEN with these pieces. */
export function boardOf(pieces: ReadonlyMap<Square, Piece>): string {
	return RANKS.map((rank) =>
		FILES.map((file) => {
			const piece = pieces.get(`${file}${rank}`);
			if (!piece) return '1';
			return piece.color === 'w' ? piece.role : piece.role.toLowerCase();
		})
			.join('')
			.replace(/1+/g, (empty) => String(empty.length))
	).join('/');
}

export function sideToMove(fen: string): Color {
	return fen.trim().split(/\s+/)[1] === 'b' ? 'b' : 'w';
}

/** True for algebraic square names such as "e4". */
export function isSquare(value: string): value is Square {
	return /^[a-h][1-8]$/.test(value);
}

/** Spoken name of a piece, e.g. "white knight". */
export function pieceName(piece: Piece): string {
	return m.piece_name({ color: piece.color, role: piece.role });
}

/** Spoken description of a square for screen readers, e.g. "e4, white knight". */
export function describeSquare(square: Square, piece: Piece | undefined): string {
	return piece
		? m.speech_piece_on_square({ square, piece: pieceName(piece) })
		: m.speech_empty_square({ square });
}

/** Squares in display order for the given orientation. */
export function orderedSquares(orientation: Color): Square[] {
	const squares: Square[] = [];
	const ranks = orientation === 'w' ? RANKS : [...RANKS].reverse();
	const files = orientation === 'w' ? FILES : [...FILES].reverse();
	for (const rank of ranks) for (const file of files) squares.push(`${file}${rank}` as Square);
	return squares;
}

/** Move the keyboard cursor one step in screen space. */
export function stepSquare(square: Square, dx: number, dy: number, orientation: Color): Square {
	const sign = orientation === 'w' ? 1 : -1;
	const file = Math.min(7, Math.max(0, FILES.indexOf(square[0] as (typeof FILES)[number]) + dx * sign));
	const rank = Math.min(8, Math.max(1, Number(square[1]) - dy * sign));
	return `${FILES[file]}${rank}` as Square;
}
