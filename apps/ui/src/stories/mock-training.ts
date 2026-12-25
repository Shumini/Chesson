/** Stands in for Rust behind the Train screen: one real puzzle, 00008 of Lichess, which knows its solution and one wrong move. */

import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fn } from 'storybook/test';
import type {
	JobDto_Serialize as Job,
	MoveDto_Serialize as Move,
	PuzzleActionDto as Action,
	PuzzleResultDto as Result
} from '#lib/bindings.ts';
import { jobs } from '#lib/jobs/jobs.svelte.ts';
import { network } from '#lib/network/network.svelte.ts';
import type { InstalledPack, PackOffer } from '#lib/puzzles/format.ts';
import { packs } from '#lib/puzzles/packs.svelte.ts';
import type { Progress, Puzzle, PuzzleMove, State } from '#lib/training/training.svelte.ts';
import { STARTER_OFFER } from './puzzle-packs.ts';

const START = 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24';

const move = (uci: string, san: string, fen: string): PuzzleMove => ({
	uci,
	san,
	fen,
	isCheck: san.endsWith('+'),
	status: 'ongoing'
});

/** The opponent, Black, begins. */
const LINE = [
	move('f2g3', 'Bxg3', 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2b1/PqP3PP/7K w - - 0 25'),
	move('e6e7', 'Rxe7', 'r6k/pp2R2p/5p1Q/3p4/8/1N1P2b1/PqP3PP/7K b - - 0 25'),
	move('b2b1', 'Qb1+', 'r6k/pp2R2p/5p1Q/3p4/8/1N1P2b1/P1P3PP/1q5K w - - 1 26'),
	move('b3c1', 'Nc1', 'r6k/pp2R2p/5p1Q/3p4/8/3P2b1/P1P3PP/1qN4K b - - 2 26'),
	move('b1c1', 'Qxc1+', 'r6k/pp2R2p/5p1Q/3p4/8/3P2b1/P1P3PP/2q4K w - - 0 27'),
	move('h6c1', 'Qxc1', 'r6k/pp2R2p/5p2/3p4/8/3P2b1/P1P3PP/2Q4K b - - 0 27')
];
export const WRONG = move('h2g3', 'hxg3', 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2P1/PqP3P1/7K b - - 0 25');

const DAY = 24 * 60 * 60 * 1000;
const NEW_YEAR = Date.UTC(2027, 0, 1, 12);
const RATINGS = [
	1500, 1562, 1507, 1548, 1586, 1551, 1520, 1549, 1575, 1601, 1578, 1598, 1617, 1596, 1577, 1594, 1611, 1628,
	1609, 1625, 1641, 1656, 1638, 1652, 1667, 1650, 1634, 1648, 1662, 1676
];

export const PROGRESS: Progress = {
	attempts: 30,
	solved: 19,
	ratings: RATINGS.map((rating, i) => ({ at: NEW_YEAR + Math.floor(i / 3) * DAY, rating })),
	themes: [
		{ theme: 'endgame', attempts: 11, solved: 6, isInPack: true },
		{ theme: 'fork', attempts: 8, solved: 7, isInPack: true },
		{ theme: 'hangingPiece', attempts: 5, solved: 4, isInPack: true },
		{ theme: 'long', attempts: 0, solved: 0, isInPack: true },
		{ theme: 'mateIn2', attempts: 6, solved: 3, isInPack: true },
		{ theme: 'middlegame', attempts: 19, solved: 13, isInPack: true },
		{ theme: 'pin', attempts: 0, solved: 0, isInPack: true },
		{ theme: 'short', attempts: 14, solved: 9, isInPack: true },
		{ theme: 'smotheredMate', attempts: 1, solved: 0, isInPack: false }
	]
};

interface Mock {
	/** The pack is not on this computer. */
	empty?: boolean;
	isProvisional?: boolean;
	progress?: Progress;
	/** What the packs on GitHub are, or why it can't be asked. */
	offers?: PackOffer[] | string;
	jobs?: Job[];
	offline?: boolean;
	/** Why the puzzles can't be opened. */
	notOpened?: string;
}

/** What the page asked for, one call each: the command and its arguments. */
export const asked = fn<(command: string, args: unknown) => void>();

/** Resolves once the mock has "downloaded" the pack: the puzzles are there from now on. */
let install: () => void = () => {};
export const installPack = () => install();

export function mockTraining(mock: Mock = {}): () => void {
	let { empty: isEmpty = false } = mock;
	const { progress = PROGRESS, offers = [STARTER_OFFER], offline = false } = mock;
	let themes: string[] = [];
	let points = 1676;
	let puzzle: Puzzle;
	const next = (number: number): void => {
		puzzle = {
			number,
			start: START,
			moves: LINE.slice(0, 1),
			stage: { kind: 'solving', hint: null },
			result: null
		};
	};
	next(1);

	const count = (solved: boolean): Result => {
		if (puzzle.result) return puzzle.result;
		const change = solved ? 14 : -11;
		points += change;
		return {
			solved,
			change,
			seconds: 38,
			puzzleRating: 1913,
			themes: ['crushing', 'hangingPiece', 'long', 'middlegame']
		};
	};
	const state = (): State => ({
		puzzle: isEmpty ? null : puzzle,
		rating: { points, isProvisional: mock.isProvisional ?? false },
		themes
	});

	function act(action: Action): void {
		const { moves } = puzzle;
		const right = LINE[moves.length]!;
		switch (action.kind) {
			case 'play': {
				if (![right.uci, right.san].includes(action.uciOrSan)) {
					puzzle = { ...puzzle, stage: { kind: 'wrong', played: WRONG }, result: count(false) };
				} else if (moves.length + 1 === LINE.length) {
					puzzle = { ...puzzle, moves: LINE, stage: { kind: 'solved' }, result: count(true) };
				} else {
					puzzle = {
						...puzzle,
						moves: LINE.slice(0, moves.length + 2),
						stage: { kind: 'solving', hint: null }
					};
				}
				return;
			}
			case 'hint':
				puzzle = {
					...puzzle,
					stage: { kind: 'solving', hint: right.uci.slice(0, 2) },
					result: count(false)
				};
				return;
			case 'retry':
				puzzle = { ...puzzle, stage: { kind: 'solving', hint: null } };
				return;
			case 'showSolution':
				puzzle = { ...puzzle, moves: LINE, stage: { kind: 'shown' }, result: count(false) };
				return;
			case 'next':
				next(puzzle.number + 1);
		}
	}

	/** The right move and the wrong one, where it can be played. */
	const legalMoves = (fen: string): Move[] => {
		const i = LINE.findIndex((move) => move.fen === fen);
		return [LINE[i + 1], ...(i === 0 ? [WRONG] : [])]
			.filter((move) => move !== undefined)
			.map(({ uci, san }) => ({ uci, san, from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: null }));
	};

	const installed = (): InstalledPack[] => (isEmpty ? [] : [STARTER_OFFER]);
	function answer(command: string, args: Record<string, unknown>): unknown {
		switch (command) {
			case 'open_training':
				if (mock.notOpened !== undefined) throw { code: 'library', message: mock.notOpened };
				return state();
			case 'act_on_puzzle':
				act(args['action'] as Action);
				return state();
			case 'choose_puzzle_themes':
				themes = args['themes'] as string[];
				return state();
			case 'puzzle_progress':
				return progress;
			case 'legal_moves':
				return legalMoves(args['fen'] as string);
			case 'suggest_moves': {
				const typed = (args['text'] as string).toLowerCase();
				return legalMoves(args['fen'] as string).filter(({ san }) => san.toLowerCase().startsWith(typed));
			}
			case 'installed_packs':
				return installed();
			case 'offered_packs':
				if (typeof offers === 'string') throw { code: 'network', message: offers };
				return offers;
			case 'background_settings':
				return { offline, notifications: true, automaticReviews: 20, hosts: [] };
			default:
				return null;
		}
	}

	// These belong to the app and not to a screen.
	packs.installed = null;
	packs.offers = null;
	packs.lookError = null;
	packs.error = null;
	jobs.all = mock.jobs ?? [];
	network.settings = { offline, notifications: true, automaticReviews: 20, hosts: [] };
	install = () => {
		isEmpty = false;
		jobs.all = [];
		packs.installed = installed();
	};

	asked.mockClear();
	mockIPC((command, args) => {
		asked(command, args);
		return answer(command, (args ?? {}) as Record<string, unknown>);
	});
	return () => {
		jobs.all = [];
		network.settings = null;
		clearMocks();
	};
}
