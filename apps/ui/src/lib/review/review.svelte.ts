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
import { isLapse, LABELS, markOf, type Mark } from './labels.ts';

export type { Report, Reviewed };

export class Review {
	/** The board with the game's moves and the side lines that the player tries. */
	readonly board = new Analyze('review');
	/** The game that is open. */
	game = $state.raw<Game | null>(null);
	/** Its moves are on the board. */
	isOpen = $state(false);
	/** Why it can't be opened. */
	error = $state<string | null>(null);

	#report = $state.raw<Report | null>(null);
	/** Goes up with each game that is opened, because an answer can come late. */
	#turn = 0;
	/** The game whose moves are on the board. */
	#onBoard: number | null = null;
	/** Ends when Rust has opened the last game that it was asked for. */
	#opening: Promise<unknown> = Promise.resolve();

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

	/** The marks of the game's moves, by the moves' ids. */
	readonly marks: ReadonlyMap<number, Mark> = $derived.by(() => {
		const marks = new SvelteMap<number, Mark>();
		this.report?.positions.forEach(({ played }, ply) => {
			const mark = played && markOf(played);
			if (mark) marks.set(this.line[ply]!, mark);
		});
		return marks;
	});

	/** The better move, where the one that was played is an Inaccuracy, a Mistake or a Blunder. */
	readonly better = $derived(this.isInGame ? this.betterAt(this.ply) : null);

	/** The next Mistake or Blunder of either player. */
	readonly nextMistake = $derived.by(() => {
		const ply = this.report?.positions.findIndex(
			({ played }, ply) => ply > this.ply && (played?.label === 'mistake' || played?.label === 'blunder')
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

	/** What was better than this half-move, if it was an Inaccuracy, a Mistake or a Blunder. */
	betterAt(ply: number): { uci: string; san: string; line: readonly string[] } | null {
		const played = this.report?.positions[ply]?.played;
		const [best] = this.report?.positions[ply - 1]?.lines ?? [];
		const san = best?.sans[0];
		if (!played || !best || san === undefined || !isLapse(played.label)) return null;
		return { uci: best.first, san, line: best.sans };
	}

	/** `Black: a5. Blunder, best was knight to c6. Evaluation +2.10.` (FR-ACC-03) */
	readonly spoken = $derived.by(() => {
		const move = spoken(this.board.moves, this.board.current);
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
		return [move, judged, evaluation].filter(Boolean).join(' ');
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
		const isNews = report.status.kind === 'done' && this.report?.status.kind === 'reviewing';
		this.#report = report;
		// The games list shows the accuracy.
		if (isNews) gameList.reload();
	}

	/** Opens a game, seen from the player's side. It is reviewed if it isn't yet. */
	open = async (game: Game): Promise<void> => {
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
			this.isOpen = true;
			if (!isOther) return;
			this.board.orientation = opened.game.mySide === 'black' ? 'b' : 'w';
			this.board.threat = false;
		} catch (e) {
			if (turn === this.#turn) this.error = messageOf(e);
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

	/** Back to where the player left the game (FR-REV-09). */
	backToGame = (): void => this.goTo(this.ply);
}

export const review = new Review();
