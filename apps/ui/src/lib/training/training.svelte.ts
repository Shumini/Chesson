/** The rated puzzles on the Train screen (UF-05), with the player's rating and the themes that they chose. */

import {
	commands,
	type PuzzleProgressDto as Progress,
	type TrainingDto_Serialize as State
} from '#lib/bindings.ts';
import { Solver } from './solver.svelte.ts';

export type { Progress, State };

export class Training extends Solver<State> {
	progress = $state.raw<Progress | null>(null);

	/** The themes that the player has just chosen, until they are saved. */
	#wanted = $state.raw<string[] | null>(null);
	#choosing: Promise<void> = Promise.resolve();

	/** The themes that the player chose. Empty for puzzles of every kind. */
	readonly themes = $derived(this.#wanted ?? this.state?.themes ?? []);

	constructor() {
		super({
			open: commands.openTraining,
			leave: commands.leaveTraining,
			act: commands.actOnPuzzle,
			puzzleOf: ({ puzzle }) => puzzle
		});
	}

	/** One choice is saved after the other, also when the player is faster. */
	chooseThemes = (themes: string[]): Promise<void> => {
		this.#wanted = themes;
		this.#choosing = this.#choosing.then(async () => {
			await this.run(async () => this.show(await commands.choosePuzzleThemes(themes)));
			// If it couldn't be saved, the choice is the one from before.
			if (this.#wanted === themes) this.#wanted = null;
		});
		return this.#choosing;
	};

	loadProgress = () => this.run(async () => void (this.progress = await commands.puzzleProgress()));

	/** Opens the game that the puzzle comes from in the browser. */
	openGame = () => this.run(() => commands.openPuzzleGame({ kind: 'rated' }));
}

export const training = new Training();
