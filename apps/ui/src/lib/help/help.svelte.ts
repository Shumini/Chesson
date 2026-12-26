/** The help and the report of a problem, from every screen. */

import { commands, type ReportPartDto as ReportPart } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import type { TopicId } from './topics.ts';

export type { ReportPart };

class Help {
	/** The page that is open. `null` while the help is closed. */
	topic = $state<TopicId | null>(null);

	show = (topic: TopicId) => (this.topic = topic);
	close = () => (this.topic = null);
}

/** Nothing of it leaves the computer unless the player saves it and gives it to somebody (FR-APP-13). */
class Report {
	isOpen = $state(false);
	/** `null` until they are put together. */
	parts = $state.raw<readonly ReportPart[] | null>(null);
	error = $state<string | null>(null);
	isSaving = $state(false);
	isSaved = $state(false);

	open = async (): Promise<void> => {
		this.isOpen = true;
		this.isSaved = false;
		this.parts = null;
		await this.#run(async () => {
			// An engine that doesn't start can be the problem.
			const engine = await commands.engineName().catch(messageOf);
			this.parts = (await commands.lookAtReport(engine)).parts;
		});
	};

	close = () => (this.isOpen = false);

	/** Saves what the player sees where they choose. */
	save = async (): Promise<void> => {
		if (this.isSaving) return;
		this.isSaving = true;
		await this.#run(async () => void (this.isSaved = (await commands.saveReport()) || this.isSaved));
		this.isSaving = false;
	};

	/** Opens the page where players write what doesn't work. */
	write = () => this.#run(() => commands.openWebPage('problems'));

	async #run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const help = new Help();
export const report = new Report();
