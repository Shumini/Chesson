/** Stands in for Rust behind the Train screen, with one real puzzle, its solution and one wrong move. */

import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fn } from 'storybook/test';
import type {
	JobDto_Serialize as Job,
	MoveDto_Serialize as Move,
	PuzzleActionDto as Action,
	PuzzleResultDto_Serialize as Result
} from '#lib/bindings.ts';
import { jobs } from '#lib/jobs/jobs.svelte.ts';
import { network } from '#lib/network/network.svelte.ts';
import type { InstalledPack, PackOffer } from '#lib/puzzles/format.ts';
import { packs } from '#lib/puzzles/packs.svelte.ts';
import type { Progress, State } from '#lib/training/training.svelte.ts';
import { MISTAKES, mockMistakes, type MistakesMock } from './mock-mistakes.ts';
import { mockRush, type RushMock } from './mock-rush.ts';
import { mockToday, type TodayMock } from './mock-today.ts';
import { STARTER_OFFER } from './puzzle-packs.ts';
import { acted, freshPuzzle, legalMoves, LINE, START, WRONG } from './puzzle.ts';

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
	/** The runs of a puzzle rush. */
	rush?: RushMock;
	/** The player's own mistakes. */
	mistakes?: MistakesMock;
	/** The plan of the day, which counts the puzzles. */
	today?: TodayMock;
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
	let isRunning = false;
	const known = { start: START, line: LINE, wrong: WRONG };
	let puzzle = freshPuzzle(known, 1);
	const rush = mockRush(mock.rush);
	const mistakes = mockMistakes(mock.mistakes);
	const today = mockToday(mock.today ?? {});

	const count = (solved: boolean): Result => {
		if (puzzle.result) return puzzle.result;
		const change = solved ? 14 : -11;
		points += change;
		today.count(solved ? 1 : 0, change);
		return {
			solved,
			change,
			seconds: 38,
			puzzleRating: 1913,
			themes: ['crushing', 'hangingPiece', 'long', 'middlegame']
		};
	};
	let isDaily = false;
	const state = (): State => ({
		puzzle: isEmpty ? null : puzzle,
		isDaily,
		rating: { points, isProvisional: mock.isProvisional ?? false },
		themes
	});

	function act(action: Action): void {
		if (action.kind === 'next') isDaily = false;
		puzzle =
			action.kind === 'next' ? freshPuzzle(known, puzzle.number + 1) : acted(known, puzzle, action, count);
	}

	/** The position belongs to one of the puzzles. */
	const legal = (fen: string): Move[] =>
		[known, ...MISTAKES].map((puzzle) => legalMoves(puzzle, fen)).find((moves) => moves.length > 1) ??
		legalMoves(known, fen);

	const installed = (): InstalledPack[] => (isEmpty ? [] : [STARTER_OFFER]);
	function answer(command: string, args: Record<string, unknown>): unknown {
		if (command === 'leave_rush' || command === 'leave_mistakes') return null;
		if (command === 'open_mistakes' || command === 'act_on_mistake')
			return mistakes(args['action'] as Action | undefined);
		const ofToday = today.answer(command, args);
		if (ofToday !== undefined) return ofToday;
		if (command.endsWith('_rush')) {
			const { run, bests } = rush(command, args);
			const isOver = run?.end === 'timeUp' || run?.end === 'missed';
			if (isOver && isRunning) today.count(run.solved, null);
			isRunning = !!run && !run.end;
			return { run, bests, hasPuzzles: !isEmpty };
		}
		switch (command) {
			case 'open_training':
				if (mock.notOpened !== undefined) throw { code: 'library', message: mock.notOpened };
				return state();
			case 'open_daily_puzzle':
				isDaily = true;
				return null;
			case 'act_on_puzzle':
				act(args['action'] as Action);
				return state();
			case 'choose_puzzle_themes':
				themes = args['themes'] as string[];
				return state();
			case 'puzzle_progress':
				return progress;
			case 'legal_moves':
				return legal(args['fen'] as string);
			case 'suggest_moves': {
				const typed = (args['text'] as string).toLowerCase();
				return legal(args['fen'] as string).filter(({ san }) => san.toLowerCase().startsWith(typed));
			}
			case 'installed_packs':
				return installed();
			case 'offered_packs':
				if (typeof offers === 'string') throw { code: 'network', message: offers };
				return offers;
			case 'background_settings':
				return { offline, notifications: true, automaticReviews: 20 };
			case 'network_hosts':
				return [];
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
	network.settings = { offline, notifications: true, automaticReviews: 20 };
	install = () => {
		isEmpty = false;
		today.install();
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
