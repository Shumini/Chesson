/** The names the player goes by (FR-IMP-10), kept in Rust. */

import { commands } from '#lib/bindings.ts';
import { gameList } from './games.svelte.ts';
import { messageOf } from './import.svelte.ts';

class MyNames {
	/** The names, in order. `null` until they are read. */
	all = $state.raw<string[] | null>(null);
	/** Why the names could not be read or changed. */
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	mark = (name: string, mine: boolean) =>
		this.#run(async () => {
			await commands.markMyName(name, mine);
			gameList.reload();
		});

	async #run(change: () => Promise<void>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.all = await commands.myNames();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const myNames = new MyNames();
