/** Offline and the notifications, two settings that Rust keeps because it works by them. */

import { commands, type BackgroundSettingsDto, type HostDto as Host } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { Host };

class Network {
	/** `null` until the settings are read. */
	settings = $state.raw<BackgroundSettingsDto | null>(null);
	/** Why they could not be read or changed. */
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	setOffline = (offline: boolean) => this.#run(() => commands.setOffline(offline));
	setNotifications = (wanted: boolean) => this.#run(() => commands.setNotifications(wanted));

	/** Reads the settings again after each change, so that the page never shows one that wasn't saved. */
	async #run(change: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.settings = await commands.backgroundSettings();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const network = new Network();
