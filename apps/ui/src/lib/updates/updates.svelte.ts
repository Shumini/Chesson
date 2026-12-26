/** The updates of the app (FR-LIC-05, FR-LIC-06). Rust looks for them and keeps the settings. */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type UpdateChannelDto as UpdateChannel,
	type UpdateStateDto_Serialize as UpdateState
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { UpdateChannel, UpdateState };

class Updates {
	/** `null` until it is known. */
	state = $state.raw<UpdateState | null>(null);
	/** Why a setting wasn't changed, or the app not started again. */
	error = $state<string | null>(null);
	isRestarting = $state(false);

	/** Even if that can't be noted, the player gets on with the app. */
	#isNewsClosed = $state(false);

	/** The version before this one, until the player has seen what is new. */
	readonly newsSince = $derived(this.#isNewsClosed ? null : (this.state?.newsSince ?? null));

	/** The version that waits to be installed. */
	readonly ready = $derived(this.state?.stage.kind === 'ready' ? this.state.stage.version : null);

	watch = () =>
		this.#run(() => {
			const events = new Channel<UpdateState>();
			events.onmessage = (state) => (this.state = state);
			return commands.watchUpdates(events);
		});

	setAutomatic = (automatic: boolean) => this.#run(() => commands.setAutomaticUpdates(automatic));
	setChannel = (channel: UpdateChannel) => this.#run(() => commands.setUpdateChannel(channel));
	/** Looks for one. It comes by itself if automatic updates are on. */
	look = () => this.#run(() => commands.lookForUpdate(false));
	/** Looks for one, and brings it in any case. */
	download = () => this.#run(() => commands.lookForUpdate(true));
	openDownloadPage = () => this.#run(() => commands.openWebPage('downloads'));
	newsSeen = () => {
		this.#isNewsClosed = true;
		return this.#run(() => commands.newsSeen());
	};

	/** Installs the update that is ready. If that works, the app ends, and does it when it starts again. */
	restart = async (): Promise<void> => {
		if (this.isRestarting) return;
		this.isRestarting = true;
		// The update may be gone by now.
		await this.#run(async () => (this.isRestarting = await commands.restartToUpdate()));
		if (this.error) this.isRestarting = false;
	};

	async #run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const updates = new Updates();
