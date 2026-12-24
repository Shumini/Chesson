/** Speaks through a live region: what the player did, and the move that is on the board now. */

import { tick, untrack } from 'svelte';

/** Who goes through the moves quickly hears only where they stop. */
const PAUSE_MS = 200;

export class Announcer {
	/** What the live region says. */
	text = $state('');

	#told: string;
	#telling: ReturnType<typeof setTimeout> | undefined;

	/** Tells of each new position. Make it while the component is set up. */
	constructor(position: () => string, words: () => string) {
		this.#told = untrack(position);
		$effect(() => {
			const now = position();
			if (now === this.#told) return;
			this.#told = now;
			clearTimeout(this.#telling);
			// What is said is read at the end of the pause, when more may be known.
			this.#telling = setTimeout(() => this.say(words()), PAUSE_MS);
		});
		$effect(() => () => clearTimeout(this.#telling));
	}

	/** Clearing the region first makes a repeated message heard again. */
	say(text: string): void {
		clearTimeout(this.#telling);
		this.text = '';
		void tick().then(() => (this.text = text));
	}
}
