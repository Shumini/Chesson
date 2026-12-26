/** The questions for a new player (FR-APP-02, UF-01). Rust knows whether they were asked. */

import { toast } from 'svelte-sonner';
import { accounts } from '#lib/accounts/accounts.svelte.ts';
import { NO_FILTERS } from '#lib/accounts/format.ts';
import { commands, type AppError, type GoalsDto as Goals, type SiteDto as Site } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import type { Answer } from './name-check.svelte.ts';

export type { Goals };

export interface Answers {
	/** The player's names at the sites where they play. */
	names: { site: Site; name: string }[];
	/** `null` if the player skipped this. */
	goals: Goals | null;
}

/** Asks a site for a player. */
export async function askFor(site: Site, name: string): Promise<Answer> {
	try {
		return { kind: 'found', name: await commands.checkPlayer(site, name) };
	} catch (e) {
		const isMissing = (e as Partial<AppError>).kind === 'invalidInput';
		return { kind: isMissing ? 'missing' : 'unknown', reason: messageOf(e) };
	}
}

export class FirstStart {
	/** Whether the player is at the questions, and sees nothing else of the app. */
	isOpen = $state(false);

	load = async (): Promise<void> => {
		try {
			this.isOpen = await commands.needsFirstStart();
		} catch {
			// The library can't be read. Today says why, and has a way to try again.
			this.isOpen = false;
		}
	};

	/** Keeps the answers and lets the player in. Returns why that failed, if it did. */
	finish = async ({ names, goals }: Answers): Promise<string | null> => {
		try {
			await commands.finishFirstStart(goals);
		} catch (e) {
			return messageOf(e);
		}
		this.isOpen = false;
		// Nobody waits for these. Their games come while the player begins.
		void this.#add(names);
		return null;
	};

	/** One after the other, because looking a name up ends the lookup before it. */
	async #add(names: Answers['names']): Promise<void> {
		for (const { site, name } of names) {
			const problem = await accounts.add(site, name, NO_FILTERS);
			if (problem !== null) toast.error(problem);
		}
	}
}

export const firstStart = new FirstStart();
