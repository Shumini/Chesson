/** A puzzle as it is on the board: which of its moves are played, and going through them once it is over. */

import type { Step } from '#lib/analyze/analyze.svelte.ts';
import { START } from '#lib/analyze/setup.svelte.ts';
import type { PuzzleDto_Serialize as Puzzle, PuzzleMoveDto as PuzzleMove } from '#lib/bindings.ts';
import { sideToMove, type Color } from '#lib/chess/fen.ts';
import { sounds } from '#lib/sounds/sounds.svelte.ts';

export type { Puzzle, PuzzleMove };

export class PuzzleOnBoard {
	puzzle = $state.raw<Puzzle | null>(null);
	/** How many of the puzzle's moves are on the board. */
	at = $state(0);

	/** The player has played the last move, or has seen the solution. */
	readonly isOver = $derived(['solved', 'shown'].includes(this.puzzle?.stage.kind ?? ''));
	/** The player's wrong move, until they try again. */
	readonly wrong: PuzzleMove | null = $derived(
		this.puzzle?.stage.kind === 'wrong' && this.at === this.puzzle.moves.length
			? this.puzzle.stage.played
			: null
	);
	/** The move that led to the position on the board. `null` before the first one. */
	readonly last: PuzzleMove | null = $derived(this.wrong ?? this.puzzle?.moves[this.at - 1] ?? null);
	/** The position on the board. Without a puzzle, that of a new game. */
	readonly fen = $derived(this.last?.fen ?? this.puzzle?.start ?? START);
	/** The position that the player has to find a move in, also while the opponent still moves. */
	readonly question = $derived(this.puzzle?.moves.at(-1)?.fen ?? '');
	readonly isMyTurn = $derived(this.puzzle?.stage.kind === 'solving' && this.at === this.puzzle.moves.length);
	/** The player has found the last move, which is on the board. */
	readonly isJustSolved = $derived(
		this.puzzle?.stage.kind === 'solved' && this.at === this.puzzle.moves.length
	);
	/** The player's side, which is at the bottom. */
	readonly side: Color = $derived(this.puzzle && sideToMove(this.puzzle.start) === 'w' ? 'b' : 'w');
	readonly hint: string | null = $derived(
		this.isMyTurn && this.puzzle?.stage.kind === 'solving' ? this.puzzle.stage.hint : null
	);

	#moving: ReturnType<typeof setTimeout> | undefined;
	readonly #pause: number;

	/** `pause` is how many milliseconds the player sees a position before the opponent moves. */
	constructor(pause: number) {
		this.#pause = pause;
	}

	/** Shows a puzzle, or how it goes on. The opponent moves after a moment. */
	show(puzzle: Puzzle): void {
		const before = this.puzzle;
		this.puzzle = puzzle;
		clearTimeout(this.#moving);
		if (puzzle.number !== before?.number) {
			this.at = 0;
			this.#later();
			return;
		}
		if (puzzle.stage.kind === 'wrong' && before.stage.kind !== 'wrong') this.#sound();
		if (this.at >= puzzle.moves.length) return;
		// The player's own move is on the board at once, and the opponent answers after a moment.
		if (puzzle.stage.kind !== 'shown') this.#move();
		this.#later();
	}

	/** Shows a puzzle with so many of its moves played, all if it isn't said, or no puzzle. */
	lay(puzzle: Puzzle | null, at = puzzle?.moves.length ?? 0): void {
		clearTimeout(this.#moving);
		this.puzzle = puzzle;
		this.at = at;
	}

	/** Puts a move that is on its way on the board at once. */
	settle(): void {
		this.lay(this.puzzle);
	}

	/** Where a step through the moves leads, or `null` if there is nothing. Only once the puzzle is over. */
	target = (step: Step): number | null => {
		if (!this.isOver) return null;
		const last = this.puzzle!.moves.length;
		const { at } = this;
		switch (step) {
			case 'first':
				return at > 0 ? 0 : null;
			case 'previous':
				return at > 0 ? at - 1 : null;
			case 'next':
				return at < last ? at + 1 : null;
			case 'last':
				return at < last ? last : null;
			default:
				return null;
		}
	};

	go = (step: Step): void => {
		clearTimeout(this.#moving);
		const to = this.target(step);
		if (to === null) return;
		const isNext = to === this.at + 1;
		this.at = to;
		if (isNext) this.#sound();
	};

	#later(): void {
		if (this.at >= (this.puzzle?.moves.length ?? 0)) return;
		this.#moving = setTimeout(() => {
			this.#move();
			this.#later();
		}, this.#pause);
	}

	#move(): void {
		this.at += 1;
		this.#sound();
	}

	#sound(): void {
		if (this.last) sounds.playMove(this.last);
	}
}
