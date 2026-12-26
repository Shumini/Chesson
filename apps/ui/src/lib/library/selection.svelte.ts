/** The games that the player chooses in the list, to do something with all of them at once (FR-REV-11). */

import { SvelteSet } from 'svelte/reactivity';
import type { GameFilterDto_Serialize as GameFilter, SelectionDto_Deserialize } from '#lib/bindings.ts';

export type Selection = SelectionDto_Deserialize;

export class GameSelection {
	/** The list shows what is chosen, and a press on a game chooses it. */
	active = $state(false);

	/** Every game that matches is chosen, except `#ids`. Otherwise `#ids` are those that are. */
	#all = $state(false);
	#ids = new SvelteSet<number>();

	start(): void {
		this.active = true;
	}

	/** Ends it. Nothing is chosen any more. */
	stop(): void {
		this.active = false;
		this.clear();
	}

	has(id: number): boolean {
		return this.#all !== this.#ids.has(id);
	}

	toggle(id: number): void {
		if (!this.#ids.delete(id)) this.#ids.add(id);
	}

	/** Chooses every game that matches the filters, also those that the page has not read. */
	selectAll(): void {
		this.#all = true;
		this.#ids.clear();
	}

	clear(): void {
		this.#all = false;
		this.#ids.clear();
	}

	/** Other games match now. Those that were chosen one by one stay so. */
	forgetAll(): void {
		if (this.#all) this.clear();
	}

	/** How many games are chosen, if so many match. */
	count(matching: number): number {
		return this.#all ? Math.max(0, matching - this.#ids.size) : this.#ids.size;
	}

	/** What is chosen, as Rust reads it. */
	of({ player, speed, pace, outcome }: GameFilter): Selection {
		const ids = [...this.#ids];
		return this.#all
			? { kind: 'matching', filter: { player, speed, pace, outcome }, except: ids }
			: { kind: 'games', ids };
	}
}
