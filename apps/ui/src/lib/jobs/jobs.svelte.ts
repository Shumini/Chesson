/** The jobs that run in the background, kept in Rust (FR-APP-07). */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type ImportStateDto_Serialize as ImportState,
	type JobChangeDto as JobChange
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList } from '#lib/library/games.svelte.ts';
import { network } from '#lib/network/network.svelte.ts';
import { packs } from '#lib/puzzles/packs.svelte.ts';
import { activity, percentDone, type Job } from './format.ts';

export type { JobChange };

class Jobs {
	/** In the order in which they were added. */
	all = $state.raw<Job[]>([]);
	/** The panel is open. */
	open = $state(false);
	/** Why a job could not be changed. */
	error = $state<string | null>(null);

	readonly activity = $derived(activity(this.all, network.settings?.offline));
	readonly percentDone = $derived(percentDone(this.all));

	/** The job that reviews games, if there is one. */
	readonly reviews = $derived(this.all.find(({ work }) => work.kind === 'review'));

	/** Starts listening. */
	watch(): Promise<void> {
		return this.#run(() => commands.watchJobs(new Channel<Job[]>((jobs) => this.#hear(jobs))));
	}

	#hear(jobs: Job[]): void {
		const reviewed = this.#reviewed;
		const downloaded = this.#downloaded;
		this.all = jobs;
		// The games list shows the accuracy of each game soon after it is known.
		if (this.#reviewed > reviewed) gameList.grow();
		if (this.#downloaded > downloaded) void packs.loadInstalled();
	}

	/** How many games were reviewed in the background. */
	get #reviewed(): number {
		const { work } = this.reviews ?? {};
		return work?.kind === 'review' ? work.done : 0;
	}

	/** How many downloads of puzzles are done. */
	get #downloaded(): number {
		return this.all.filter(({ work, state }) => work.kind === 'download' && state.kind === 'done').length;
	}

	show = () => {
		this.error = null;
		this.open = true;
	};

	change = (job: Job, change: JobChange) => this.#run(() => commands.changeJob(job.id, change));

	/** The report of an import that has ended, or `null` if it can't be read. */
	async report(id: Job['id']): Promise<ImportState | null> {
		let report: ImportState | null = null;
		await this.#run(async () => (report = await commands.importReport(id)));
		return report;
	}

	async #run(command: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await command();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const jobs = new Jobs();
