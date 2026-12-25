/** The puzzle on the Train screen (UF-05). Rust chooses it, checks each move and keeps the rating. */

import {
	commands,
	type PuzzleActionDto as Action,
	type PuzzleDto_Serialize as Puzzle,
	type PuzzleMoveDto as PuzzleMove,
	type PuzzleProgressDto as Progress,
	type TrainingDto_Serialize as State
} from '#lib/bindings.ts';
import { sideToMove, type Color } from '#lib/chess/fen.ts';
import { messageOf } from '#lib/errors.ts';
import { sounds } from '#lib/sounds/sounds.svelte.ts';
import type { Step } from '#lib/analyze/analyze.svelte.ts';

export type { Action, Progress, Puzzle, PuzzleMove, State };

/** How long the player sees the position before the opponent moves. */
const PAUSE_MS = 500;

export class Training {
	/** `null` until Rust has answered. */
	state = $state.raw<State | null>(null);
	progress = $state.raw<Progress | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);
	/** How many of the puzzle's moves are on the board. */
	at = $state(0);

	#moving: ReturnType<typeof setTimeout> | undefined;
	#isActing = false;
	/** The themes that the player has just chosen, until they are saved. */
	#wanted = $state.raw<string[] | null>(null);
	#choosing: Promise<void> = Promise.resolve();

	/** The themes that the player chose. Empty for puzzles of every kind. */
	readonly themes = $derived(this.#wanted ?? this.state?.themes ?? []);
	readonly puzzle: Puzzle | null = $derived(this.state?.puzzle ?? null);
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
	/** The position on the board. */
	readonly fen = $derived(this.last?.fen ?? this.puzzle?.start ?? '');
	/** The position that the player has to find a move in, also while the opponent still moves. */
	readonly question = $derived(this.puzzle?.moves.at(-1)?.fen ?? '');
	readonly isMyTurn = $derived(this.puzzle?.stage.kind === 'solving' && this.at === this.puzzle.moves.length);
	/** The player's side, which is at the bottom. */
	readonly side: Color = $derived(this.puzzle && sideToMove(this.puzzle.start) === 'w' ? 'b' : 'w');
	readonly hint: string | null = $derived(
		this.isMyTurn && this.puzzle?.stage.kind === 'solving' ? this.puzzle.stage.hint : null
	);

	/** Shows the puzzle as the player left it, or a first one. */
	open = () => this.#run(async () => this.#show(await commands.openTraining()));

	/** The player's time stands still until the next `open`. */
	leave = (): void => {
		clearTimeout(this.#moving);
		// A move that was on its way is there when the player comes back.
		this.at = this.puzzle?.moves.length ?? 0;
		void commands.leaveTraining().catch(() => {});
	};

	/**
	 * Does something with the puzzle. The second press of a double click on "Next puzzle" lands on the hint of the new
	 * one, so nothing gives that away before the opponent has moved.
	 */
	act = async (action: Action) => {
		if (this.#isActing || (this.at === 0 && !this.isOver)) return;
		this.#isActing = true;
		await this.#run(async () => this.#show(await commands.actOnPuzzle(action)));
		this.#isActing = false;
	};

	/** Plays a move in UCI or SAN. A wrong one before it is taken back. What goes wrong is thrown. */
	play = async (uciOrSan: string): Promise<void> => {
		if (this.puzzle?.stage.kind === 'wrong') this.#show(await commands.actOnPuzzle({ kind: 'retry' }));
		this.#show(await commands.actOnPuzzle({ kind: 'play', uciOrSan }));
		this.error = null;
	};

	/** One choice is saved after the other, also when the player is faster. */
	chooseThemes = (themes: string[]): Promise<void> => {
		this.#wanted = themes;
		this.#choosing = this.#choosing.then(async () => {
			await this.#run(async () => this.#show(await commands.choosePuzzleThemes(themes)));
			// If it couldn't be saved, the choice is the one from before.
			if (this.#wanted === themes) this.#wanted = null;
		});
		return this.#choosing;
	};

	loadProgress = () => this.#run(async () => void (this.progress = await commands.puzzleProgress()));

	/** Opens the game that the puzzle comes from in the browser. */
	openGame = () => this.#run(commands.openPuzzleGame);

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

	#show(state: State): void {
		const before = this.puzzle;
		this.state = state;
		const { puzzle } = this;
		if (!puzzle) return;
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

	#later(): void {
		if (this.at >= (this.puzzle?.moves.length ?? 0)) return;
		this.#moving = setTimeout(() => {
			this.#move();
			this.#later();
		}, PAUSE_MS);
	}

	#move(): void {
		this.at += 1;
		this.#sound();
	}

	#sound(): void {
		if (this.last) sounds.playMove(this.last);
	}

	async #run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const training = new Training();
