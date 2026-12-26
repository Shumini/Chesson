/** The game that is reviewed: its moves, those that the player tries in it, and what the engine found (UF-03). */

import { Channel } from '@tauri-apps/api/core';
import { SvelteMap } from 'svelte/reactivity';
import { Analyze } from '#lib/analyze/analyze.svelte.ts';
import { numbered, pathTo, spoken, type StudyMove } from '#lib/analyze/move-rows.ts';
import { formatScore, shortScore, type Evaluation } from '#lib/analyze/score.ts';
import {
	commands,
	type ReviewDto_Serialize as Report,
	type ReviewedPositionDto_Serialize as Reviewed
} from '#lib/bindings.ts';
import { sanToSpeech } from '#lib/chess/speech.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList, type Game } from '#lib/library/games.svelte.ts';
import { m } from '#lib/paraglide/messages.js';
import { consequenceOf } from './arrows.ts';
import type { Effort } from './depth.ts';
import { explain, inShort } from './explain.ts';
import { isGrave, isLapse, LABELS, type Label } from './labels.ts';

export type { Report, Reviewed };

const isSameEffort = (a: Effort | null, b: Effort) => a?.kind === b.kind && a.value === b.value;

export class Review {
	/** The board with the game's moves and the side lines that the player tries. */
	readonly board = new Analyze('review');
	/** The game that is open. */
	game = $state.raw<Game | null>(null);
	/** Its moves are on the board. */
	isOpen = $state(false);
	/** The recap stands in front of the game, until the player goes on to the review (FR-REV-22). */
	isRecapOpen = $state(false);
	/** There is no game to go back to: none was reviewed yet, or the last one isn't in the library any more. */
	isEmpty = $state(false);
	/** How often a deep review came that the player had asked for. */
	deepened = $state(0);
	/** Why it can't be opened. */
	error = $state<string | null>(null);

	#report = $state.raw<Report | null>(null);
	/** Goes up with each game that is opened, because an answer can come late. */
	#turn = 0;
	/** The last turn whose game is open, or could not be opened. */
	#ended = 0;
	/** The game whose moves are on the board. */
	#onBoard: number | null = null;
	/** Ends when Rust has opened the last game that it was asked for. */
	#opening: Promise<unknown> = Promise.resolve();
	/** The best move that was played with the button, and the half-move that was on the board before. */
	#tried: { id: number; from: number } | null = null;

	/** What is known about the game that is open. */
	readonly report = $derived(this.#report?.game === this.game?.id ? this.#report : null);

	/** The moves of the game by their half-move, the start position first. What the player adds is not among them. */
	readonly line: readonly number[] = $derived.by(() => {
		const { moves } = this.board;
		const line = [0];
		const most = this.report?.of ?? Infinity;
		for (let next = moves.get(0)?.children[0]; next !== undefined && line.length < most;) {
			line.push(next);
			next = moves.get(next)?.children[0];
		}
		return line;
	});

	/** The half-move at which the player is, or at which they left the game. */
	readonly ply = $derived.by(() => {
		const path = pathTo(this.board.moves, this.board.current.id);
		return Math.max(
			0,
			path.findLastIndex((id, i) => this.line[i] === id)
		);
	});

	/** Whether the board shows a position of the game, not one of a side line. */
	readonly isInGame = $derived(this.line[this.ply] === this.board.current.id);

	/** What the engine found in the position on the board. */
	readonly position = $derived(this.isInGame ? this.report?.positions[this.ply] : undefined);

	/** The kinds of the game's moves, by the moves' ids. */
	readonly kinds: ReadonlyMap<number, Label> = $derived.by(() => {
		const kinds = new SvelteMap<number, Label>();
		this.report?.positions.forEach(({ played }, ply) => {
			if (played) kinds.set(this.line[ply]!, played.label);
		});
		// A best move that wasn't played can be tried beside the game.
		this.line.forEach((id, ply) => {
			const best = this.report?.positions[ply]?.lines[0]?.first;
			const found = this.board.moves
				.get(id)
				?.children.find((child) => this.board.moves.get(child)?.uci === best);
			if (found !== undefined && found !== this.line[ply + 1]) kinds.set(found, 'best');
		});
		return kinds;
	});

	/** The better move, where the one that was played is an Inaccuracy or worse. */
	readonly better = $derived(this.isInGame ? this.betterAt(this.ply) : null);

	/** What the move on the board leads to, for the arrows. */
	readonly consequence = $derived.by(() => {
		const explanation = this.better && this.position?.played?.explanation;
		return explanation ? consequenceOf(explanation, this.position?.lines[0]?.first) : [];
	});

	/** The best move instead of the last one of the game. `null` if that was the best. */
	readonly bestInstead = $derived.by(() => {
		const best = this.report?.positions[this.ply - 1]?.lines[0]?.first;
		const isKnown = this.isInGame && this.position !== undefined;
		return isKnown && best !== undefined && best !== this.board.current.uci ? best : null;
	});

	/** The move of the game that the best one stands on the board for. */
	readonly insteadOf = $derived.by(() => {
		const { id, parent } = this.board.current;
		const isBest = !this.isInGame && this.kinds.get(id) === 'best' && parent === this.line[this.ply];
		// After its last move, the game has nothing that the best move could stand for.
		return isBest && this.ply + 1 < this.line.length ? this.ply + 1 : null;
	});

	/** The next Mistake, Miss or Blunder of either player. */
	readonly nextMistake = $derived.by(() => {
		const ply = this.report?.positions.findIndex(
			({ played }, ply) => ply > this.ply && !!played && isGrave(played.label)
		);
		return ply === undefined || ply === -1 ? null : ply;
	});

	/** Who is better in the position on the board. */
	get evaluation(): Evaluation | null {
		if (!this.position) return this.isInGame ? null : this.board.evaluation;
		const { whitePercent, score } = this.position;
		// Where the game is over, the result says more than a mate in 0.
		if (this.board.current.status !== 'ongoing') return this.board.evaluation;
		return { whitePercent, text: formatScore(score), short: shortScore(score) };
	}

	/** The move of the game that this half-move is. */
	moveAt(ply: number): StudyMove | undefined {
		const id = this.line[ply];
		return id === undefined ? undefined : this.board.moves.get(id);
	}

	/** `12... a5`. */
	nameOf(ply: number): string {
		const move = this.moveAt(ply);
		return move && ply > 0 ? numbered(this.board.moves, move) : m.review_graph_start();
	}

	/** What was better than this half-move, if it was an Inaccuracy or worse. */
	betterAt(ply: number): { uci: string; san: string; line: readonly string[] } | null {
		const played = this.report?.positions[ply]?.played;
		const [best] = this.report?.positions[ply - 1]?.lines ?? [];
		const san = best?.sans[0];
		if (!played || !best || san === undefined || !isLapse(played.label)) return null;
		return { uci: best.first, san, line: best.sans };
	}

	/** What was wrong with this half-move (FR-REV-07). `write` says how a move stands in the sentence. */
	explanationAt(ply: number, write: (san: string) => string): string | null {
		const explanation = this.report?.positions[ply]?.played?.explanation;
		const better = this.betterAt(ply);
		if (!explanation || !better) return null;
		const answer = this.report!.positions[ply]!.lines[0]?.sans[0] ?? null;
		return explain(explanation, { best: better.san, answer }, write);
	}

	/** The same in a few words, for a critical moment. */
	momentAt({ ply }: Report['moments'][number]): string {
		const explanation = this.report?.positions[ply]?.played?.explanation;
		// The other moments are those where a mate was let go and nothing else was lost.
		return explanation ? inShort(explanation) : m.review_moment_missed();
	}

	/** `Black: a5. Blunder, best was knight to c6. Loses the knight. Evaluation +2.10.` (FR-ACC-03) */
	readonly spoken = $derived.by(() => {
		const move = spoken(this.board.moves, this.board.current);
		if (this.insteadOf !== null) return `${move} ${m.review_judged({ label: LABELS.best })}`;
		if (!this.position) return move;
		const { played, score } = this.position;
		const { better } = this;
		const label = played && LABELS[played.label];
		const judged =
			label &&
			(better
				? m.review_judged_with_best({ label, move: sanToSpeech(better.san) })
				: m.review_judged({ label }));
		const isOver = this.board.current.status !== 'ongoing';
		const evaluation = isOver ? null : m.review_evaluation({ score: formatScore(score) });
		const explained = this.explanationAt(this.ply, sanToSpeech);
		return [move, judged, explained, evaluation].filter(Boolean).join(' ');
	});

	/** Listens to the reviews and to the engine from now on. */
	watch = async (): Promise<void> => {
		void this.board.watch();
		try {
			await commands.watchReview(new Channel<Report>((report) => this.#hear(report)));
		} catch (e) {
			this.error = messageOf(e);
		}
	};

	#hear(report: Report): void {
		const before = this.report;
		const isDone = report.status.kind === 'done' && before?.status.kind === 'reviewing';
		const awaited = before?.queuedDeep;
		const isDeeper = !!awaited && !report.queuedDeep && isSameEffort(report.deep, awaited);
		this.#report = report;
		// The games list shows the accuracy.
		if (isDone || isDeeper) gameList.reload();
		if (isDeeper) this.deepened += 1;
	}

	/**
	 * Goes back to the game that was reviewed last, also before the app was closed (FR-REV-25). A game that is open stays
	 * at its move, unless it was deleted. One that got more moves is opened again.
	 */
	resume = async (): Promise<void> => {
		// The game that the player chose comes first, also when it can't be opened.
		if (this.#turn !== this.#ended || (this.game && this.error !== null)) return;
		const turn = this.#turn;
		try {
			const last = await commands.lastReview();
			if (turn !== this.#turn) return;
			this.error = null;
			this.isEmpty = last === null;
			const { game } = this;
			const isLonger = game?.id === last?.id && game?.moves !== last?.moves;
			if (last === null) this.game = null;
			// The player has seen its recap.
			else if (!game || isLonger) await this.open(last, { recap: false });
		} catch (e) {
			// A game that is open can still be looked at.
			if (turn === this.#turn && !this.game) this.error = messageOf(e);
		}
	};

	/** The player goes to another screen. A game that could not be opened is not what they come back to. */
	leave = (): void => {
		if (this.error === null) return;
		this.error = null;
		this.game = null;
	};

	/** Opens a game, seen from the player's side. It is reviewed if it isn't yet. */
	open = async (game: Game, { recap = true } = {}): Promise<void> => {
		const turn = (this.#turn += 1);
		this.error = null;
		if (this.#onBoard !== game.id) this.isOpen = false;
		this.game = game;
		try {
			// One after another, so that the last game is also the one that stays open in Rust.
			const before = this.#opening;
			const opening = before.then(() => (turn === this.#turn ? commands.openReview(game.id) : null));
			this.#opening = opening.catch(() => {});
			const opened = await opening;
			if (!opened || turn !== this.#turn) return;
			const isOther = this.#onBoard !== game.id;
			this.game = opened.game;
			this.board.take(opened.study, isOther ? 0 : this.board.at);
			this.#onBoard = game.id;
			if (isOther) this.#tried = null;
			this.isOpen = true;
			if (!isOther) return;
			this.board.orientation = opened.game.mySide === 'black' ? 'b' : 'w';
			this.board.threat = false;
			// A game without moves has nothing to count.
			this.isRecapOpen = recap && opened.study.moves[0]!.children.length > 0;
		} catch (e) {
			if (turn === this.#turn) this.error = messageOf(e);
		} finally {
			if (turn === this.#turn) this.#ended = turn;
		}
	};

	/** Goes on with a review that stopped. */
	retry = async (): Promise<void> => {
		if (this.game) await this.open(this.game);
	};

	/** Goes to a half-move of the game. */
	goTo = (ply: number): void => {
		this.board.at = this.line[ply] ?? this.board.at;
	};

	/** Plays the best move on the board instead of the last one of the game. */
	showBest = async (): Promise<void> => {
		const best = this.bestInstead;
		if (best === null) return;
		const { board, ply } = this;
		const { at } = board;
		this.goTo(ply - 1);
		let isPlayed = false;
		try {
			const answer = await board.play(best);
			isPlayed = answer.kind !== 'refused';
			if (answer.kind !== 'refused') this.#tried = { id: answer.at, from: ply };
		} finally {
			if (!isPlayed) board.at = at;
		}
	};

	/** Back to where the player left the game (FR-REV-09), also from a line that goes on from the best move. */
	backToGame = (): void => {
		const { board } = this;
		const tried = this.#tried;
		const isAfterBest =
			tried !== null &&
			this.kinds.get(tried.id) === 'best' &&
			pathTo(board.moves, board.current.id).includes(tried.id);
		this.goTo(isAfterBest ? tried.from : (this.insteadOf ?? this.ply));
	};
}

export const review = new Review();
