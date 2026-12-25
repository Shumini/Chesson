/** Puzzles without a clock on the Train screen, one after the other. Rust chooses them and checks each move (UF-05). */

import type { PuzzleActionDto as Action } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { PuzzleOnBoard, type Puzzle } from './puzzle-board.svelte.ts';

export type { Action };

/** How long the player sees the position before the opponent moves. */
const PAUSE_MS = 500;

/** The commands behind a kind of puzzles. */
interface Source<State> {
	/** The puzzle as the player left it, or a first one. */
	open: () => Promise<State>;
	/** The player's time stands still. */
	leave: () => Promise<unknown>;
	act: (action: Action) => Promise<State>;
	puzzleOf: (state: State) => Puzzle | null;
}

export class Solver<State> {
	/** `null` until Rust has answered. */
	state = $state.raw<State | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);
	readonly board = new PuzzleOnBoard(PAUSE_MS);

	readonly #source: Source<State>;
	#isActing = false;

	constructor(source: Source<State>) {
		this.#source = source;
	}

	/** Shows the puzzle as the player left it, or a first one. */
	open = (): Promise<void> => this.run(async () => this.show(await this.#source.open()));

	/** The player's time stands still until the next `open`. */
	leave = (): void => {
		this.board.settle();
		void this.#source.leave().catch(() => {});
	};

	/**
	 * Does something with the puzzle. The second press of a double click on "Next puzzle" lands on the hint of the new
	 * one, so nothing gives that away before the opponent has moved.
	 */
	act = async (action: Action): Promise<void> => {
		if (this.#isActing || (this.board.at === 0 && !this.board.isOver)) return;
		this.#isActing = true;
		await this.run(async () => this.show(await this.#source.act(action)));
		this.#isActing = false;
	};

	/** Plays a move in UCI or SAN. A wrong one before it is taken back. What goes wrong is thrown. */
	play = async (uciOrSan: string): Promise<void> => {
		const { act } = this.#source;
		if (this.board.puzzle?.stage.kind === 'wrong') this.show(await act({ kind: 'retry' }));
		this.show(await act({ kind: 'play', uciOrSan }));
		this.error = null;
	};

	protected show(state: State): void {
		this.state = state;
		const puzzle = this.#source.puzzleOf(state);
		if (puzzle) this.board.show(puzzle);
		else this.board.lay(null);
	}

	protected async run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}
