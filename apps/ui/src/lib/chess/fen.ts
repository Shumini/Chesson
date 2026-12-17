/** Pure helpers for reading positions. The rules live in Rust; this only draws. */

export type Color = 'w' | 'b';
export type Role = 'K' | 'Q' | 'R' | 'B' | 'N' | 'P';
export interface Piece {
	color: Color;
	role: Role;
}
export type Square = `${'a' | 'b' | 'c' | 'd' | 'e' | 'f' | 'g' | 'h'}${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8}`;

export const FILES = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'] as const;
export const RANKS = [8, 7, 6, 5, 4, 3, 2, 1] as const;

const ROLE_NAMES: Record<Role, string> = {
	K: 'king',
	Q: 'queen',
	R: 'rook',
	B: 'bishop',
	N: 'knight',
	P: 'pawn'
};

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

export function sideToMove(fen: string): Color {
	return fen.trim().split(/\s+/)[1] === 'b' ? 'b' : 'w';
}

/** True for algebraic square names such as "e4". */
export function isSquare(value: string): value is Square {
	return /^[a-h][1-8]$/.test(value);
}

/** Spoken name of a piece, e.g. "white knight". */
export function pieceName(piece: Piece): string {
	return `${piece.color === 'w' ? 'white' : 'black'} ${ROLE_NAMES[piece.role]}`;
}

/** Spoken description of a square for screen readers, e.g. "e4, white knight". */
export function describeSquare(square: Square, piece: Piece | undefined): string {
	return `${square}, ${piece ? pieceName(piece) : 'empty'}`;
}

/** Squares in display order for the given orientation. */
export function orderedSquares(orientation: Color): Square[] {
	const squares: Square[] = [];
	const ranks = orientation === 'w' ? RANKS : [...RANKS].reverse();
	const files = orientation === 'w' ? FILES : [...FILES].reverse();
	for (const rank of ranks) for (const file of files) squares.push(`${file}${rank}` as Square);
	return squares;
}

export function isLightSquare(square: Square): boolean {
	const file = FILES.indexOf(square[0] as (typeof FILES)[number]);
	const rank = Number(square[1]);
	return (file + rank) % 2 === 0;
}

/** Move the keyboard cursor one step in screen space. */
export function stepSquare(square: Square, dx: number, dy: number, orientation: Color): Square {
	const sign = orientation === 'w' ? 1 : -1;
	const file = Math.min(7, Math.max(0, FILES.indexOf(square[0] as (typeof FILES)[number]) + dx * sign));
	const rank = Math.min(8, Math.max(1, Number(square[1]) - dy * sign));
	return `${FILES[file]}${rank}` as Square;
}
