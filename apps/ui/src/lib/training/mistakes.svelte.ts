/** The player's own mistakes as puzzles on the Train screen (FR-TAC-05, UF-06). */

import {
	commands,
	type LessonDto_Serialize as Lesson,
	type MistakesDto_Serialize as State
} from '#lib/bindings.ts';
import { Solver } from './solver.svelte.ts';

export type { Lesson, State };

export class Mistakes extends Solver<State> {
	constructor() {
		super({
			open: commands.openMistakes,
			leave: commands.leaveMistakes,
			act: commands.actOnMistake,
			puzzleOf: ({ mistake }) => mistake?.puzzle ?? null
		});
	}
}

export const mistakes = new Mistakes();
