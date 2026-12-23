/** The file with all of the player's data (FR-DAT-09), for the Settings screen. */

import { commands, type DataFileDto as DataFile } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { DataFile };

class Data {
	/** `null` until it is known. */
	file = $state.raw<DataFile | null>(null);
	/** Why it could not be read, or its folder not opened. */
	error = $state<string | null>(null);

	load = () => this.#run(async () => void (this.file = await commands.dataFile()));
	openFolder = () => this.#run(() => commands.openDataFolder());

	async #run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const data = new Data();
