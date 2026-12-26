/** How much time the player has a day, and for how many tasks (FR-TOD-01). Rust keeps it, because it makes the plan. */

import { commands, type PlanSettingsDto as Settings } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { Settings };

class PlanSettings {
	/** `null` until they are read. */
	current = $state.raw<Settings | null>(null);
	/** Why they could not be read or changed. */
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	change = (settings: Settings) => this.#run(() => commands.setPlanSettings(settings));

	/** Reads them again after each change, so that the page never shows one that wasn't saved. */
	async #run(change: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.current = await commands.planSettings();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const planSettings = new PlanSettings();
