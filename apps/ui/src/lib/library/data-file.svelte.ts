/** The file with all of the player's data (FR-DAT-09), for the Settings screen. */

import {
	commands,
	type DataFileDto as DataFile,
	type OfferedFolderDto as OfferedFolder
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { DataFile, OfferedFolder };

class Data {
	/** `null` until it is known. */
	file = $state.raw<DataFile | null>(null);
	/** Why it could not be read, its folder not opened, or a folder not be used. */
	error = $state<string | null>(null);
	/** The folder that the player looks at before the library moves there. */
	offered = $state.raw<OfferedFolder | null>(null);
	moveError = $state<string | null>(null);
	isMoving = $state(false);

	load = () => this.#run(async () => void (this.file = await commands.dataFile()));
	openFolder = () => this.#run(() => commands.openDataFolder());

	/** Lets the player choose a folder for it. */
	chooseFolder = () => this.#offer(commands.chooseLibraryFolder);
	/** Offers the folder that it was in at first. */
	offerFirstFolder = () => this.#offer(commands.firstLibraryFolder);

	closeOffer = () => {
		if (!this.isMoving) this.offered = null;
	};

	/** Moves it to the folder that the player looks at. If that works, the app ends, and does it when it starts again. */
	move = async (): Promise<void> => {
		if (!this.offered || this.isMoving) return;
		this.isMoving = true;
		this.moveError = null;
		try {
			await commands.moveLibrary(this.offered.id);
		} catch (e) {
			this.moveError = messageOf(e);
			this.isMoving = false;
		}
	};

	#offer = (ask: () => Promise<OfferedFolder | null>) =>
		this.#run(async () => {
			this.moveError = null;
			this.offered = await ask();
		});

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
