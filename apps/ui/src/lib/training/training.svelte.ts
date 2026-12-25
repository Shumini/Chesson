/** The puzzle on the Train screen (UF-05). Rust chooses it, checks each move and keeps the rating. */

import {
	commands,
	type PuzzleActionDto as Action,
	type PuzzleProgressDto as Progress,
	type TrainingDto_Serialize as State
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { PuzzleOnBoard } from './puzzle-board.svelte.ts';

export type { Action, Progress, State };

/** How long the player sees the position before the opponent moves. */
const PAUSE_MS = 500;

export class Training {
	/** `null` until Rust has answered. */
	state = $state.raw<State | null>(null);
	progress = $state.raw<Progress | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);
	readonly board = new PuzzleOnBoard(PAUSE_MS);

	#isActing = false;
	/** The themes that the player has just chosen, until they are saved. */
	#wanted = $state.raw<string[] | null>(null);
	#choosing: Promise<void> = Promise.resolve();

	/** The themes that the player chose. Empty for puzzles of every kind. */
	readonly themes = $derived(this.#wanted ?? this.state?.themes ?? []);

	/** Shows the puzzle as the player left it, or a first one. */
	open = () => this.#run(async () => this.#show(await commands.openTraining()));

	/** The player's time stands still until the next `open`. */
	leave = (): void => {
		this.board.settle();
		void commands.leaveTraining().catch(() => {});
	};

	/**
	 * Does something with the puzzle. The second press of a double click on "Next puzzle" lands on the hint of the new
	 * one, so nothing gives that away before the opponent has moved.
	 */
	act = async (action: Action) => {
		if (this.#isActing || (this.board.at === 0 && !this.board.isOver)) return;
		this.#isActing = true;
		await this.#run(async () => this.#show(await commands.actOnPuzzle(action)));
		this.#isActing = false;
	};

	/** Plays a move in UCI or SAN. A wrong one before it is taken back. What goes wrong is thrown. */
	play = async (uciOrSan: string): Promise<void> => {
		if (this.state?.puzzle?.stage.kind === 'wrong') this.#show(await commands.actOnPuzzle({ kind: 'retry' }));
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
	openGame = () => this.#run(() => commands.openPuzzleGame({ kind: 'rated' }));

	#show(state: State): void {
		this.state = state;
		if (state.puzzle) this.board.show(state.puzzle);
		else this.board.lay(null);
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
