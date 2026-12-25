/** Puzzle 00008 of Lichess, with one wrong move, for the mocks of the Train screen. */

import type { PuzzleMove } from '#lib/training/puzzle-board.svelte.ts';

export const START = 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24';

const move = (uci: string, san: string, fen: string): PuzzleMove => ({
	uci,
	san,
	fen,
	isCheck: san.endsWith('+'),
	status: 'ongoing'
});

/** The opponent, Black, begins. */
export const LINE = [
	move('f2g3', 'Bxg3', 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2b1/PqP3PP/7K w - - 0 25'),
	move('e6e7', 'Rxe7', 'r6k/pp2R2p/5p1Q/3p4/8/1N1P2b1/PqP3PP/7K b - - 0 25'),
	move('b2b1', 'Qb1+', 'r6k/pp2R2p/5p1Q/3p4/8/1N1P2b1/P1P3PP/1q5K w - - 1 26'),
	move('b3c1', 'Nc1', 'r6k/pp2R2p/5p1Q/3p4/8/3P2b1/P1P3PP/1qN4K b - - 2 26'),
	move('b1c1', 'Qxc1+', 'r6k/pp2R2p/5p1Q/3p4/8/3P2b1/P1P3PP/2q4K w - - 0 27'),
	move('h6c1', 'Qxc1', 'r6k/pp2R2p/5p2/3p4/8/3P2b1/P1P3PP/2Q4K b - - 0 27')
];
export const WRONG = move('h2g3', 'hxg3', 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2P1/PqP3P1/7K b - - 0 25');
