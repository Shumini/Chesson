import { describe, expect, it } from 'vitest';
import {
	describeSquare,
	isSquare,
	orderedSquares,
	pieceName,
	boardOf,
	piecesFromFen,
	sideToMove,
	stepSquare
} from './fen.ts';

const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';

describe('fen helpers', () => {
	it('reads the starting position', () => {
		const pieces = piecesFromFen(START);
		expect(pieces.size).toBe(32);
		expect(pieces.get('e1')).toEqual({ color: 'w', role: 'K' });
		expect(pieces.get('d8')).toEqual({ color: 'b', role: 'Q' });
		expect(sideToMove(START)).toBe('w');
	});

	it('returns an empty board for garbage', () => {
		expect(piecesFromFen('nonsense').size).toBe(0);
		expect(piecesFromFen('9/9/9/9/9/9/9/9 w - - 0 1').size).toBe(0);
	});

	it('orders squares by orientation', () => {
		expect(orderedSquares('w')[0]).toBe('a8');
		expect(orderedSquares('b')[0]).toBe('h1');
		expect(orderedSquares('w')).toHaveLength(64);
	});

	it('describes squares and pieces', () => {
		expect(describeSquare('g1', { color: 'w', role: 'N' })).toBe('g1, white knight');
		expect(describeSquare('e4', undefined)).toBe('e4, empty');
		expect(pieceName({ color: 'b', role: 'Q' })).toBe('black queen');
	});

	it('recognises square names', () => {
		expect(isSquare('e4')).toBe(true);
		expect(isSquare('h8')).toBe(true);
		expect(isSquare('a0')).toBe(false);
		expect(isSquare('i1')).toBe(false);
		expect(isSquare('e44')).toBe(false);
	});

	it('steps the keyboard cursor in screen space and clamps at edges', () => {
		expect(stepSquare('e4', 0, -1, 'w')).toBe('e5');
		expect(stepSquare('e4', 0, -1, 'b')).toBe('e3');
		expect(stepSquare('a1', -1, 1, 'w')).toBe('a1');
	});
});

it.each(['8/8/8/8/8/8/8/8', '4k3/1P6/8/8/3Pp3/8/8/R3K2R', START.split(' ')[0]!])(
	'writes the board %s again',
	(board) => {
		expect(boardOf(piecesFromFen(board))).toBe(board);
	}
);
