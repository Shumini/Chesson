/**
 * The boards where the player tries moves, on the Analyze screen and in the review, and the engine that thinks about
 * them. They live in Rust.
 */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type BoardDto as Board,
	type AnalysisDto_Serialize as Analysis,
	type EngineChoiceDto_Serialize as EngineChoice,
	type EngineSettingsDto_Serialize as EngineSettings,
	type RefusalDto as Refusal,
	type StudyAnswerDto_Serialize as Answer,
	type StudyChangeDto as Change
} from '#lib/bindings.ts';
import type { Color } from '#lib/chess/fen.ts';
import { messageOf } from '#lib/errors.ts';
import { remembered } from '#lib/layout/remembered.svelte.ts';
import { gameList } from '#lib/library/games.svelte.ts';
import { alternative, lastOf, movesById, type Study, type StudyMove } from './move-rows.ts';
import { START } from './setup.svelte.ts';
import { evaluationOf, outcomeOf, type Evaluation } from './score.ts';

export type { Analysis, Answer, Change, EngineChoice, EngineSettings, Refusal };

const start: StudyMove = {
	id: 0,
	parent: null,
	children: [],
	san: '',
	uci: '',
	fen: START,
	isCheck: false,
	status: 'ongoing',
	comment: '',
	glyphs: []
};

/** What is shown until Rust has answered. */
const EMPTY: Study = {
	revision: 0,
	moves: [start],
	white: null,
	black: null,
	result: '*',
	canUndo: false,
	isSaved: false
};

/**
 * How deep the engine looks at a new position before it looks for the threat there. Enough to tell who is better, and
 * done in a moment.
 */
const FIRST_LOOK_DEPTH = 14;

export type Step = 'first' | 'previous' | 'next' | 'last' | 'lineAbove' | 'lineBelow';

/** Counts the wishes of all boards, because they share the engine. */
let wishes = 0;

export class Analyze {
	/** Which board of Rust's this is. */
	readonly board: Board;
	study = $state.raw<Study>(EMPTY);
	/** The move whose position is on the board. */
	at = $state(0);
	orientation = $state<Color>('w');
	/** Show what the other side threatens, not the best moves. */
	threat = $state(false);
	/** The move whose comment is being written. */
	commentOn = $state<number | null>(null);
	/** Why the engine could not be asked. */
	engineError = $state<string | null>(null);

	#news = $state.raw<Analysis | null>(null);
	/** Goes up with each wish, so that late news about an earlier position is told apart. */
	#wish = $state(0);
	#nothingToFind = $state(false);
	/** The threat is asked for, but the engine evaluates the position first, because a threat doesn't say who is better. */
	#isFirstLook = $state(false);
	/** The last evaluation, the position it is of, and whether the engine looked deep enough to go on to the threat. */
	#evaluated = $state.raw<{ fen: string; evaluation: Evaluation; isEnough: boolean } | null>(null);
	/** The position that the engine was asked about last, and whether for the threat in it. */
	#askedAbout = '';
	#isAboutThreat = false;

	readonly moves = $derived(movesById(this.study));
	readonly current: StudyMove = $derived(this.moves.get(this.at) ?? this.study.moves[0]!);
	/** What the engine says about the position on the board. `null` until it says something. */
	readonly news = $derived.by(() => {
		if (this.#news?.id !== this.#wish) return null;
		// These lines are not the threats that the player waits for.
		return this.#isFirstLook ? { ...this.#news, depth: 0, lines: [] } : this.#news;
	});
	/** In check there is no threat to look for. */
	readonly nothingToFind = $derived(this.threat && this.#nothingToFind);

	/** Rust has told what the analysis is. */
	readonly isLoaded = $derived(this.study.revision > 0);
	/** Nothing was played, written or set up yet. */
	readonly isBlank = $derived(
		this.study.moves.length === 1 && this.study.moves[0]!.fen === START && !this.study.moves[0]!.comment
	);

	/** Who is better. The last evaluation stays until the one of a new position is there, if it is on its way. */
	get evaluation(): Evaluation | null {
		const isComing = !this.engineError && this.news?.state.kind !== 'failed';
		const isShown = isComing || this.#evaluated?.fen === this.current.fen;
		return outcomeOf(this.current) ?? (isShown ? (this.#evaluated?.evaluation ?? null) : null);
	}

	constructor(board: Board = 'analysis') {
		this.board = board;
	}

	/** Reads the analysis, and listens to the engine from now on. */
	watch = async (): Promise<void> => {
		try {
			await commands.watchAnalysis(new Channel<Analysis>((news) => this.#hear(news)));
			await this.load();
		} catch (e) {
			this.engineError = messageOf(e);
		}
	};

	/** Reads the board. The first time it is seen as the player left it, the analysis also before the app was closed. */
	load = async (): Promise<void> => {
		const isFirst = !this.isLoaded;
		const { study, at, fromBlack } = await commands.study(this.board);
		if (!this.#show(study) || !isFirst) return;
		this.at = at;
		this.orientation = fromBlack ? 'b' : 'w';
	};

	/** Notes where the player is in the analysis, for the next start of the app. */
	keepPlace = (): void => {
		if (this.isLoaded) void commands.lookAtMove(this.at, this.orientation === 'b').catch(() => {});
	};

	#nextWish(): number {
		wishes += 1;
		this.#wish = wishes;
		return wishes;
	}

	#hear(news: Analysis): void {
		this.#news = news;
		if (news.id !== this.#wish || this.#isAboutThreat) return;
		const evaluation = evaluationOf(news.lines);
		if (!evaluation) return;
		const isEnough = news.depth >= FIRST_LOOK_DEPTH || ['finished', 'timeUp'].includes(news.state.kind);
		this.#evaluated = { fen: this.#askedAbout, evaluation, isEnough };
		if (this.#isFirstLook && isEnough) void this.think();
	}

	/**
	 * Lets the engine think about the position on the board. With the threat on, it evaluates the position first, unless
	 * whoever asks knows already who is better.
	 */
	think = async (isJudged = false): Promise<void> => {
		const id = this.#nextWish();
		this.engineError = null;
		this.#askedAbout = this.current.fen;
		this.#nothingToFind = this.threat && this.current.isCheck;
		const isOver = this.current.status !== 'ongoing';
		const isEvaluated = this.#evaluated?.fen === this.current.fen && this.#evaluated.isEnough;
		this.#isFirstLook = this.threat && !isOver && !isEvaluated && !isJudged;
		this.#isAboutThreat = this.threat && !this.#isFirstLook;
		try {
			const { board, at } = this;
			const order = { id, board, at, lines: remembered.engine.lines, isThreat: this.#isAboutThreat };
			const isAsked = await commands.startAnalysis(order);
			if (id !== this.#wish || isAsked) return;
			this.#nothingToFind = true;
			await commands.stopAnalysis(this.#nextWish());
		} catch (e) {
			if (id === this.#wish) this.engineError = messageOf(e);
		}
	};

	stop = async (): Promise<void> => {
		this.#evaluated = null;
		await commands.stopAnalysis(this.#nextWish()).catch(() => {});
	};

	/** Changes the analysis. A text that can't be loaded is refused, and what else goes wrong is thrown. */
	change = async (change: Change): Promise<Answer> => {
		const answer = await commands.changeStudy(this.board, this.current.id, change);
		if (answer.kind === 'refused') return answer;
		// The same number can mean another move now.
		if (['load', 'open', 'openReview', 'openPuzzle', 'clear', 'undo'].includes(change.kind))
			this.commentOn = null;
		if (this.#show(answer.study)) this.at = answer.at;
		return answer;
	};

	/** Plays a move from where the player is. A move that can't be played is thrown. */
	play = (uciOrSan: string): Promise<Answer> => this.change({ kind: 'play', uciOrSan });

	save = async (): Promise<void> => {
		this.#show(await commands.saveStudy());
		gameList.reload();
	};

	/**
	 * Shows a game that was opened on this board, at this move. The answer that opened it may come after a newer one
	 * about the same game, which stays.
	 */
	take(study: Study, at: number): void {
		this.#show(study);
		this.at = at;
	}

	/** Shows this answer, unless a newer one was faster. */
	#show(study: Study): boolean {
		if (study.revision <= this.study.revision) return false;
		this.study = study;
		return true;
	}

	/** Where a step leads, or `null` if there is nothing. */
	target(step: Step): number | null {
		const { id, parent, children } = this.current;
		switch (step) {
			case 'first':
				return id === 0 ? null : 0;
			case 'previous':
				return parent;
			case 'next':
				return children[0] ?? null;
			case 'last':
				return children.length === 0 ? null : lastOf(this.moves, id);
			case 'lineAbove':
				return alternative(this.moves, id, -1);
			case 'lineBelow':
				return alternative(this.moves, id, 1);
		}
	}

	go = (step: Step): void => {
		this.at = this.target(step) ?? this.at;
	};
}

export const analyze = new Analyze();

/** What the engine may use, for the Settings screen. */
class EngineOptions {
	/** `null` until they are read. */
	settings = $state.raw<EngineSettings | null>(null);
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	set = (choice: EngineChoice) => this.#run(() => commands.setEngineSettings(choice));

	/** Reads them again after each change, so that the page never shows one that wasn't saved. */
	async #run(change: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.settings = await commands.engineSettings();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const engineOptions = new EngineOptions();
