/** Stands in for Rust behind the player's own mistakes: two real ones, as the review of a game found them. */

import type {
	GameDto_Serialize as Game,
	LessonDto_Serialize as Lesson,
	MistakesDto_Serialize as State,
	PuzzleActionDto as Action
} from '#lib/bindings.ts';
import { acted, freshPuzzle, move, type Known } from './puzzle.ts';
import { GAME } from './reviewed-game.ts';

interface Mistake extends Known {
	game: Game;
	ply: number;
	lesson: Lesson;
}

export const MISTAKES: readonly Mistake[] = [
	{
		game: { ...GAME, id: 12, playedOn: '2026-12-18' },
		ply: 15,
		start: 'r1bqkb1r/ppp2ppp/2np1n2/4p3/3PP3/2N2N2/PPP1BPPP/R1BQ1RK1 b kq - 0 7',
		line: [
			move('c6d4', 'Nxd4', 'r1bqkb1r/ppp2ppp/3p1n2/4p3/3nP3/2N2N2/PPP1BPPP/R1BQ1RK1 w kq - 0 8'),
			move('f3d4', 'Nxd4', 'r1bqkb1r/ppp2ppp/3p1n2/4p3/3NP3/2N5/PPP1BPPP/R1BQ1RK1 b kq - 0 8')
		],
		wrong: move('c1g5', 'Bg5', 'r1bqkb1r/ppp2ppp/3p1n2/4p1B1/3nP3/2N2N2/PPP1BPPP/R2Q1RK1 b kq - 1 8'),
		lesson: {
			played: 'Bg5',
			label: 'blunder',
			best: 'Nxd4',
			answer: 'Nxe2+',
			explanation: { kind: 'misses', tactic: null, gain: { kind: 'back' } }
		}
	},
	{
		game: { ...GAME, id: 9, white: 'Cleo Brandt', black: 'Ann Marlowe', mySide: 'black', playedOn: null },
		ply: 58,
		start: '6k1/p1pn1pp1/8/2pP1Qp1/2P5/P1P2P2/1q1Nr3/5RK1 w - - 4 29',
		line: [
			move('d2e4', 'Ne4', '6k1/p1pn1pp1/8/2pP1Qp1/2P1N3/P1P2P2/1q2r3/5RK1 b - - 5 29'),
			move('e2g2', 'Rg2+', '6k1/p1pn1pp1/8/2pP1Qp1/2P1N3/P1P2P2/1q4r1/5RK1 w - - 6 30')
		],
		wrong: move('d7f8', 'Nf8', '5nk1/p1p2pp1/8/2pP1Qp1/2P1N3/P1P2P2/1q2r3/5RK1 w - - 6 30'),
		lesson: {
			played: 'Nf8',
			label: 'blunder',
			best: 'Rg2+',
			answer: 'Nf6+',
			explanation: { kind: 'missesMate', moves: 3 }
		}
	}
];

export interface MistakesMock {
	/** How many of the player's games are reviewed. */
	mine?: number;
	/** How many games of others are. */
	others?: number;
	/** How many puzzles there are, and how many of them are solved. */
	puzzles?: number;
	solved?: number;
}

/** Has another game of the player reviewed, with one more puzzle in it. */
let review: () => void = () => {};
export const reviewGame = () => review();

export function mockMistakes({ mine = 9, others = 0, puzzles = 14, solved = 5 }: MistakesMock = {}) {
	let done = solved;
	review = () => {
		mine += 1;
		puzzles += 1;
	};
	let number = 1;
	const mistake = () => MISTAKES[(number - 1) % MISTAKES.length]!;
	let puzzle = freshPuzzle(mistake(), number);

	return (action?: Action): State => {
		if (action?.kind === 'next') {
			number += 1;
			puzzle = freshPuzzle(mistake(), number);
		} else if (action) {
			puzzle = acted(mistake(), puzzle, action, (isSolved) => {
				if (puzzle.result) return puzzle.result;
				if (isSolved) done = Math.min(done + 1, puzzles);
				return { solved: isSolved, change: null, seconds: 21, puzzleRating: null, themes: [] };
			});
		}
		const { game, ply, lesson } = mistake();
		const isOver = ['solved', 'shown'].includes(puzzle.stage.kind);
		return {
			reviewed: mine + others,
			mine,
			puzzles,
			solved: done,
			mistake: puzzles === 0 ? null : { puzzle, game, ply, lesson: isOver ? lesson : null }
		};
	};
}
