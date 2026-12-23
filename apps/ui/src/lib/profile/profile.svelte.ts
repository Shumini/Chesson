/** The player's name and the names they play under at clubs and tournaments (FR-APP-18), kept in Rust. */

import { toast } from 'svelte-sonner';
import { commands, type ProfileDto_Serialize as Profile } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList } from '#lib/library/games.svelte.ts';
import { m } from '#lib/paraglide/messages.js';

class PlayerProfile {
	/** `null` until it is read. */
	current = $state.raw<Profile | null>(null);
	/** Why it could not be read or changed. */
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	setName = (name: string) =>
		this.#run(async () => {
			await commands.setProfileName(name);
			gameList.reload();
			toast.success(name.trim() === '' ? m.profile_name_removed() : m.profile_name_saved());
		});

	/** Adds a name that the player goes by at a club or a tournament, or removes it. */
	mark = (name: string, mine: boolean) =>
		this.#run(async () => {
			await commands.markMyName(name, mine);
			gameList.reload();
		});

	async #run(change: () => Promise<void>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.current = await commands.profile();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const profile = new PlayerProfile();
