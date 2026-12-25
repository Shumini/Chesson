/** Puzzle 00008 of Lichess, with one wrong move, for the mocks of the Train screen. */

import type {
	MoveDto_Serialize as Move,
	PuzzleActionDto as Action,
	PuzzleResultDto_Serialize as Result
} from '#lib/bindings.ts';
import type { Puzzle, PuzzleMove } from '#lib/training/puzzle-board.svelte.ts';

export const START = 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24';

export const move = (uci: string, san: string, fen: string): PuzzleMove => ({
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

/** A puzzle with its solution, the opponent's first move before it, and one wrong move. */
export interface Known {
	start: string;
	line: readonly PuzzleMove[];
	wrong: PuzzleMove;
}

export const freshPuzzle = ({ start, line }: Known, number: number): Puzzle => ({
	number,
	start,
	moves: line.slice(0, 1),
	stage: { kind: 'solving', hint: null },
	result: null
});

/** The puzzle after the player has done this. `count` is asked for the result each time that something decides it. */
export function acted(
	{ line, wrong }: Known,
	puzzle: Puzzle,
	action: Action,
	count: (solved: boolean) => Result
): Puzzle {
	const { moves } = puzzle;
	const all = [...line];
	const solving = (hint: string | null) => ({ kind: 'solving', hint }) as const;
	switch (action.kind) {
		case 'play': {
			const right = line[moves.length]!;
			if (![right.uci, right.san].includes(action.uciOrSan))
				return { ...puzzle, stage: { kind: 'wrong', played: wrong }, result: count(false) };
			if (moves.length + 1 === line.length)
				return { ...puzzle, moves: all, stage: { kind: 'solved' }, result: count(true) };
			return { ...puzzle, moves: line.slice(0, moves.length + 2), stage: solving(null) };
		}
		case 'hint':
			return { ...puzzle, stage: solving(line[moves.length]!.uci.slice(0, 2)), result: count(false) };
		case 'retry':
			return { ...puzzle, stage: solving(null) };
		case 'showSolution':
			return { ...puzzle, moves: all, stage: { kind: 'shown' }, result: count(false) };
		case 'next':
			return puzzle;
	}
}

/** The moves of a puzzle that can be played in this position: the right one, and at the start the wrong one. */
export function legalMoves({ line, wrong }: Known, fen: string): Move[] {
	const i = line.findIndex((move) => move.fen === fen);
	return [line[i + 1], ...(i === 0 ? [wrong] : [])]
		.filter((move) => move !== undefined)
		.map(({ uci, san }) => ({ uci, san, from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: null }));
}
