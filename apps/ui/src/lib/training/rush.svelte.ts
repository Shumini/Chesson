/** A puzzle rush (FR-TAC-07). Rust chooses the puzzles, checks the moves, and has the clock that counts. */

import {
	commands,
	type RushDto_Serialize as State,
	type RushKindDto as Kind,
	type RushRunDto_Serialize as Run
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { PuzzleOnBoard } from './puzzle-board.svelte.ts';

export type { Kind, Run, State };

/** How long the player sees the position before the opponent moves. Their time runs, so it is short. */
const PAUSE_MS = 250;
/** How long a finished puzzle stays on the board, so that the player sees whether it was right. */
const RESULT_MS = 500;
const TICK_MS = 100;

export class Rush {
	/** `null` until Rust has answered. */
	state = $state.raw<State | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);
	/** Until the time is up. `null` in a run without a limit. */
	secondsLeft = $state<number | null>(null);
	/** The puzzle on the board is finished, and the next one comes in a moment. */
	isShowingResult = $state(false);
	readonly board = new PuzzleOnBoard(PAUSE_MS);

	readonly run: Run | null = $derived(this.state?.run ?? null);
	readonly isOver = $derived(this.run !== null && this.run.end !== null && !this.isShowingResult);

	/** One command after the other, so that an old answer never replaces a newer one. */
	#asking: Promise<void> = Promise.resolve();
	#ticking: ReturnType<typeof setInterval> | undefined;
	#isOpen = false;

	/** Shows the run as it is now, or the choice of one. */
	open = (): Promise<void> => {
		this.#isOpen = true;
		return this.#run(() => this.#ask(commands.openRush));
	};

	/** The time of a run goes on, but the player doesn't think about the puzzle until the next `open`. */
	leave = (): void => {
		this.#isOpen = false;
		clearInterval(this.#ticking);
		this.board.settle();
		void commands.leaveRush().catch(() => {});
	};

	start = (kind: Kind): Promise<void> => this.#run(() => this.#ask(() => commands.startRush(kind)));

	stop = (): Promise<void> => this.#run(() => this.#ask(commands.stopRush));

	/**
	 * Plays a move in UCI or SAN in the puzzle on the board, and waits until the next one can be played. The second click
	 * of a double click does nothing, because its puzzle is over by then. What goes wrong is thrown.
	 */
	play = async (uciOrSan: string): Promise<void> => {
		const { puzzle } = this.board;
		if (!puzzle) return;
		await this.#ask(() => commands.playInRush(puzzle.number, uciOrSan));
		this.error = null;
	};

	/** Puts a puzzle of the run that is over on the board, where the player began. */
	look = (number: number): void => {
		const puzzle = this.run?.done.find((puzzle) => puzzle.number === number);
		if (puzzle) this.board.lay(puzzle, 1);
	};

	/** Opens the game that the puzzle on the board comes from in the browser. */
	openGame = (): Promise<void> =>
		this.#run(async () => {
			const { puzzle } = this.board;
			if (puzzle) await commands.openPuzzleGame({ kind: 'rush', number: puzzle.number });
		});

	#ask(command: () => Promise<State>): Promise<void> {
		const answer = this.#asking.then(async () => this.#show(await command()));
		this.#asking = answer.catch(() => {});
		return answer;
	}

	async #show(state: State): Promise<void> {
		const { board } = this;
		const last = state.run?.last ?? null;
		const isResult = last !== null && last.number === board.puzzle?.number && board.puzzle.result === null;
		this.isShowingResult = isResult;
		this.state = state;
		this.#countDown();
		if (isResult) {
			board.show(last);
			await new Promise((resolve) => setTimeout(resolve, RESULT_MS));
			this.isShowingResult = false;
		}
		const puzzle = this.run?.puzzle ?? this.run?.done.at(-1) ?? null;
		// A new puzzle begins with the opponent's move, and one that was missed goes on to its solution.
		if (puzzle && this.#isOpen && (this.run?.puzzle || isResult)) board.show(puzzle);
		else board.lay(puzzle);
	}

	#countDown(): void {
		clearInterval(this.#ticking);
		const { run } = this;
		const left = run?.millisecondsLeft ?? null;
		this.secondsLeft = left === null ? null : Math.ceil(left / 1000);
		if (left === null || !run?.isRunning || !this.#isOpen) return;
		const end = performance.now() + left;
		this.#ticking = setInterval(() => {
			const rest = Math.max(end - performance.now(), 0);
			this.secondsLeft = Math.ceil(rest / 1000);
			if (rest > 0) return;
			clearInterval(this.#ticking);
			// Rust's clock decides.
			void this.#run(() => this.#ask(commands.openRush));
		}, TICK_MS);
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

export const rush = new Rush();
