/** Stands in for Rust behind the Analyze screen and the review of a game. It answers with what the story gives it, and knows no rules. */

import type { ReviewChoice } from '#lib/review/depth.ts';
import type { Channel } from '@tauri-apps/api/core';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fn } from 'storybook/test';
import type {
	AnalysisDto_Serialize as Analysis,
	DeepChoiceDto as DeepChoice,
	DraftCheckDto_Serialize as DraftCheck,
	DraftDto_Serialize as Draft,
	EffortDto as Effort,
	GameDto_Serialize as Game,
	GameQueryDto_Serialize as GameQuery,
	MoveDto_Serialize as Move,
	OpenedGameDto_Serialize as Opened,
	OrderDto as Order,
	ReviewDto_Serialize as Report,
	StudyAnswerDto_Serialize as Answer,
	StudyChangeDto as Change,
	StudyDto_Serialize as Study
} from '#lib/bindings.ts';
import { START } from './chessboard-positions.ts';
import { mockLibrary } from './mock-library.ts';
import { EMPTY } from './studies.ts';

const everyRight = { whiteShort: true, whiteLong: true, blackShort: true, blackLong: true };

/** Three lines from the start position, as Stockfish could write them. */
export const LINES: Analysis['lines'] = [
	{
		score: { kind: 'cp', value: 34 },
		whitePercent: 53.1,
		depth: 24,
		first: 'e2e4',
		sans: ['e4', 'e5', 'Nf3', 'Nc6', 'Bb5', 'a6', 'Ba4', 'Nf6', 'O-O', 'Be7', 'Re1', 'b5', 'Bb3']
	},
	{
		score: { kind: 'cp', value: 28 },
		whitePercent: 52.6,
		depth: 24,
		first: 'd2d4',
		sans: ['d4', 'Nf6', 'c4', 'e6', 'Nf3', 'd5', 'Nc3', 'Be7', 'Bf4', 'O-O', 'e3']
	},
	{
		score: { kind: 'cp', value: -7 },
		whitePercent: 49.4,
		depth: 24,
		first: 'f2f4',
		sans: ['f4', 'd5', 'Nf3', 'g6', 'g3', 'Bg7']
	}
];

const depth = (value: number, seconds: number): DeepChoice => ({
	effort: { kind: 'depth', value },
	seconds,
	isDefault: value === 22
});
const time = (value: number, seconds: number): DeepChoice => ({
	effort: { kind: 'seconds', value },
	seconds,
	isDefault: false
});
/** On a computer with 8 cores. */
export const DEEP_CHOICES: DeepChoice[] = [
	depth(18, 24),
	depth(20, 48),
	depth(22, 97),
	depth(24, 195),
	depth(26, 393),
	time(1, 36),
	time(3, 107),
	time(10, 356),
	time(30, 1068)
];

/** What a year of games can get, of which some have a quick review. */
export const MANY_CHOICES: ReviewChoice[] = [
	{ effort: null, games: 1112, seconds: 1700, isDefault: true },
	...DEEP_CHOICES.map(({ effort, seconds }) => ({
		effort,
		games: 1156,
		seconds: seconds * 1156,
		isDefault: false
	}))
];

export interface Mock {
	study?: Study;
	/** The move and the side from which the player looked at it last. */
	left?: { at?: number; fromBlack?: boolean };
	/** What the engine says to every order, or to each one. */
	news?: Partial<Analysis> | ((order: Order) => Partial<Analysis>);
	/** There is no threat to look for. */
	nothingToFind?: boolean;
	/** What becomes of the analysis. Without it, a change changes nothing. */
	change?: (change: Change, at: number) => Answer | undefined;
	/** The moves that can be played, in every position. Without it, those of the start position. */
	dests?: Move[];
	suggestions?: Move[];
	/** The games in the library. */
	games?: Game[];
	/** The game that is reviewed, and what is known about it when it is opened. */
	opened?: Opened;
	report?: Report;
	/** The deep reviews that the game can still have. */
	deepChoices?: DeepChoice[];
	/** Why a game can't be opened. */
	notOpened?: string;
	/** What is wrong with a position. */
	check?: (draft: Draft) => Partial<DraftCheck>;
}

/** What the page asked for, one call each: the command and its arguments. */
export const asked = fn<(command: string, args: unknown) => void>();

export function mockAnalysis(mock: Mock = {}): () => void {
	const {
		left,
		news,
		nothingToFind = false,
		change,
		suggestions = [],
		games = [],
		check,
		opened,
		dests = START.dests
	} = mock;
	const study = opened?.study ?? mock.study ?? EMPTY;
	let engine: Channel<Analysis> | undefined;
	let revision = 1;
	let reviews: Channel<Report> | undefined;
	let report = mock.report;
	const tellReview = (change: Partial<Report>): null => {
		if (report) reviews?.onmessage((report = { ...report, ...change }));
		return null;
	};

	function answer(command: string, args: Record<string, unknown>): unknown {
		switch (command) {
			case 'legal_moves':
				return dests;
			case 'watch_analysis':
				engine = args['events'] as Channel<Analysis>;
				return null;
			case 'start_analysis': {
				const order = args['order'] as Order;
				if (nothingToFind && order.isThreat) return false;
				const { id, lines } = order;
				const state = { kind: 'thinking' } as const;
				const all = { state, engine: 'Stockfish 19', depth: 24, nodesPerSecond: 1_240_000, lines: LINES };
				const message = { ...all, id, ...(typeof news === 'function' ? news(order) : news) };
				setTimeout(() => engine?.onmessage({ ...message, lines: message.lines.slice(0, lines) }));
				return true;
			}
			case 'study':
				return { study, at: 0, fromBlack: false, ...left };
			case 'save_study':
				return { ...study, revision: (revision += 1), isSaved: true };
			case 'study_pgn':
				return '1. e4 *';
			case 'change_study': {
				const at = args['at'] as number;
				const changed = change?.(args['change'] as Change, at);
				if (changed?.kind === 'refused') return changed;
				const next = changed ?? { kind: 'changed', study, at };
				return { ...next, study: { ...next.study, revision: (revision += 1) } };
			}
			case 'watch_review':
				reviews = args['events'] as Channel<Report>;
				return tellReview({});
			case 'deep_review_choices':
				return mock.deepChoices ?? DEEP_CHOICES;
			case 'request_deep_review':
				return tellReview({ queuedDeep: args['effort'] as Effort });
			case 'cancel_deep_review':
				return tellReview({ queuedDeep: null });
			case 'show_review':
				return tellReview({ pass: args['pass'] as Report['pass'] });
			case 'open_review':
				if (mock.notOpened !== undefined) throw { code: 'notFound', message: mock.notOpened };
				return opened;
			case 'review_pgn':
				return '1. d4 { [%eval 0.19] } *';
			case 'save_picture':
				return true;
			case 'list_games':
				return mockLibrary(games)(args['query'] as GameQuery);
			case 'suggest_moves':
				return suggestions;
			case 'read_position': {
				const [board, side, rights = '', enPassant] = (args['fen'] as string).split(' ');
				if (!side) throw new Error('No position');
				return {
					board,
					isWhiteToMove: side === 'w',
					castling: {
						whiteShort: rights.includes('K'),
						whiteLong: rights.includes('Q'),
						blackShort: rights.includes('k'),
						blackLong: rights.includes('q')
					},
					enPassant: enPassant === '-' ? null : enPassant
				};
			}
			case 'check_position': {
				const draft = args['draft'] as Draft;
				const fen = `${draft.board} ${draft.isWhiteToMove ? 'w' : 'b'} - - 0 1`;
				return { fen, problems: [], castling: everyRight, enPassant: [], ...check?.(draft) };
			}
			default:
				return null;
		}
	}

	asked.mockClear();
	mockIPC((command, args) => {
		asked(command, args);
		return answer(command, (args ?? {}) as Record<string, unknown>);
	});
	return clearMocks;
}
