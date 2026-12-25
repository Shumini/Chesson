/** The game that was reviewed last, for the way back to it on the History screen (FR-REV-25). */

import { commands } from '#lib/bindings.ts';
import type { Game } from '#lib/library/games.svelte.ts';

export class LastReview {
	/** `null` if there is none in the library, or it can't be read. */
	game = $state.raw<Game | null>(null);

	#turn = 0;

	read = async (): Promise<void> => {
		const turn = (this.#turn += 1);
		// The list of games below says what is wrong with the library.
		const game = await commands.lastReview().catch(() => null);
		if (turn === this.#turn) this.game = game;
	};
}

export const lastReview = new LastReview();
