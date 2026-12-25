/** The puzzle packs on this computer and those that can be downloaded (FR-DAT-01, FR-DAT-02). */

import { commands } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { network } from '#lib/network/network.svelte.ts';
import type { InstalledPack, PackName, PackOffer } from './format.ts';

class Packs {
	/** `null` until they are read. */
	installed = $state.raw<InstalledPack[] | null>(null);
	/** `null` until GitHub has answered. */
	offers = $state.raw<PackOffer[] | null>(null);
	/** Why GitHub couldn't be asked. */
	lookError = $state<string | null>(null);
	/** Why something else didn't work. */
	error = $state<string | null>(null);

	/** Reads what is there, and asks what there is to download unless the player has the app offline. */
	load = async () => {
		await this.loadInstalled();
		if (!network.settings) await network.load();
		if (!network.settings?.offline) await this.look();
	};

	loadInstalled = () => this.#run(async () => void (this.installed = await commands.installedPacks()));

	/** Asks GitHub what there is to download. */
	look = async () => {
		this.lookError = null;
		try {
			this.offers = await commands.offeredPacks();
		} catch (e) {
			this.lookError = messageOf(e);
		}
	};

	download = (pack: PackName) => this.#run(() => commands.downloadPack(pack));

	delete = (pack: PackName) =>
		this.#run(async () => {
			await commands.deletePack(pack);
			this.installed = await commands.installedPacks();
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

export const packs = new Packs();
