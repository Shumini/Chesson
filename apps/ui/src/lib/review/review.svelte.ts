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
import { sideToMove } from '#lib/chess/fen.ts';
import { sanToSpeech } from '#lib/chess/speech.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList, type Game } from '#lib/library/games.svelte.ts';
import { m } from '#lib/paraglide/messages.js';
import { explain, inShort } from './explain.ts';
import { isLapse, LABELS, type Label } from './labels.ts';

export type { Report, Reviewed };

export class Review {
	/** The board with the game's moves and the side lines that the player tries. */
	readonly board = new Analyze('review');
	/** The game that is open. */
	game = $state.raw<Game | null>(null);
	/** Its moves are on the board. */
	isOpen = $state(false);
	/** The recap stands in front of the game, until the player goes on to the review (FR-REV-22). */
	isRecapOpen = $state(false);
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

	/** The kinds of the game's moves, by the moves' ids. */
	readonly kinds: ReadonlyMap<number, Label> = $derived.by(() => {
		const kinds = new SvelteMap<number, Label>();
		this.report?.positions.forEach(({ played }, ply) => {
			if (played) kinds.set(this.line[ply]!, played.label);
		});
		return kinds;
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

	/** What was wrong with this half-move (FR-REV-07). `write` says how a move stands in the sentence. */
	explanationAt(ply: number, write: (san: string) => string): string | null {
		const explanation = this.report?.positions[ply]?.played?.explanation;
		const better = this.betterAt(ply);
		if (!explanation || !better) return null;
		const isWhite = sideToMove(this.moveAt(ply)!.fen) === 'b';
		const chance = (at: number) => {
			const { whitePercent } = this.report!.positions[at]!;
			return isWhite ? whitePercent : 100 - whitePercent;
		};
		const answer = this.report!.positions[ply]!.lines[0]?.sans[0] ?? null;
		const situation = { best: better.san, answer, before: chance(ply - 1), after: chance(ply) };
		return explain(explanation, situation, write);
	}

	/** The same in a few words, for a critical moment. */
	momentAt({ ply, loss, isMissedWin }: Report['moments'][number]): string {
		const explanation = this.report?.positions[ply]?.played?.explanation;
		const short = explanation ? inShort(explanation) : null;
		if (short !== null) return short;
		return isMissedWin ? m.review_moment_missed() : m.review_moment_loss({ percent: Math.round(loss) });
	}

	/** `Black: a5. Blunder, best was knight to c6. Loses the knight. Evaluation +2.10.` (FR-ACC-03) */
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
			// A game without moves has nothing to count.
			this.isRecapOpen = opened.study.moves[0]!.children.length > 0;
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
