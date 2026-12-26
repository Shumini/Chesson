/** The window that has many games reviewed at once, which History and a large import open (FR-REV-11, UF-11). */

import { toast } from 'svelte-sonner';
import { commands } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { jobs } from '#lib/jobs/jobs.svelte.ts';
import type { Selection } from '#lib/library/selection.svelte.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Effort, ReviewChoice } from './depth.ts';

/** Every game of the library. */
const ALL: Selection = {
	kind: 'matching',
	filter: { player: '', speed: null, pace: null, outcome: null },
	except: []
};

class ManyReviews {
	open = $state(false);
	choices = $state.raw<ReviewChoice[]>([]);

	#selection = ALL;
	#onstarted: (() => void) | undefined;

	/** Asks which review these games get. `onstarted` is called once they wait for it. */
	async ask(selection: Selection = ALL, onstarted?: () => void): Promise<void> {
		try {
			this.choices = await commands.offeredReviews(selection);
		} catch (e) {
			toast.error(messageOf(e));
			return;
		}
		this.#selection = selection;
		this.#onstarted = onstarted;
		this.open = true;
	}

	start = async (effort: Effort | null): Promise<void> => {
		const count = await commands.requestReviews(this.#selection, effort);
		this.#onstarted?.();
		toast.success(m.review_many_started({ count }), {
			action: { label: m.jobs_card_show(), onClick: jobs.show }
		});
	};
}

export const manyReviews = new ManyReviews();
