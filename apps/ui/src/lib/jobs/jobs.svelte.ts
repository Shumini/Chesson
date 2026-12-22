/** The jobs that run in the background, kept in Rust (FR-APP-07). */

import { Channel } from '@tauri-apps/api/core';
import { commands, type JobChangeDto as JobChange } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { activity, type Job } from './format.ts';

export type { JobChange };

class Jobs {
	/** In the order in which they were added. */
	all = $state.raw<Job[]>([]);
	/** The panel is open. */
	open = $state(false);
	/** Why a job could not be changed. */
	error = $state<string | null>(null);

	readonly activity = $derived(activity(this.all));

	/** Starts listening. */
	watch(): Promise<void> {
		return this.#run(() => commands.watchJobs(new Channel<Job[]>((jobs) => (this.all = jobs))));
	}

	show = () => {
		this.error = null;
		this.open = true;
	};

	change = (job: Job, change: JobChange) => this.#run(() => commands.changeJob(job.id, change));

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
