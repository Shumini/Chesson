/** Whether the library can be used, and the way out if not (NFR-REL-08, UF-16). */

import { toast } from 'svelte-sonner';
import {
	commands,
	type LibraryProblemDto_Serialize as LibraryProblem,
	type LibraryStateDto_Serialize as LibraryState
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';

export type { LibraryProblem };

class Recovery {
	/** Why the library can't be used. `null` if it can. */
	problem = $state.raw<LibraryProblem | null>(null);
	/** Why the way out didn't work. */
	error = $state<string | null>(null);
	isRescuing = $state(false);
	/** How many games were saved from the damaged library. `null` before that. */
	rescued = $state<number | null>(null);
	isStarting = $state(false);
	#start: LibraryState['start'] = { kind: 'same' };

	/** Before anything else needs the library. */
	load = () => this.#look(commands.libraryState);

	/** Has the whole library read, which can take a while. */
	check = () => this.#look(commands.checkLibrary);

	/** Tells what became of restoring a backup or deleting everything, if this start had to do that. */
	tell(): void {
		const start = this.#start;
		if (start.kind === 'replaced' && !this.problem) toast.success(m.backup_restored());
		if (start.kind === 'inUse') toast.error(m.backup_restore_waits(), { duration: Infinity });
		if (start.kind === 'failed') {
			toast.error(m.backup_not_restored({ reason: start.reason }), { duration: Infinity });
		}
		if (start.kind === 'erased' && start.left.length === 0) toast.success(m.erase_done());
		else if (start.kind === 'erased') {
			toast.warning(m.erase_left({ files: listed(start.left) }), { duration: Infinity });
		}
		if (start.kind === 'notErased') {
			toast.error(m.erase_failed({ reason: start.reason }), { duration: Infinity });
		}
	}

	/** Looks again, for example after the player has put the file back, and starts the page again if it is there. */
	retry = async (): Promise<void> => {
		await this.load();
		if (!this.problem && !this.error) location.reload();
	};

	/** Saves the games that can still be read, where the player wants them. */
	rescue = async (): Promise<void> => {
		this.isRescuing = true;
		await this.#run(async () => {
			const rescued = await commands.rescueGames();
			if (rescued !== null) this.rescued = rescued;
		});
		this.isRescuing = false;
	};

	/** Starts the app again with an empty library. If that works, the app ends. */
	startEmpty = async (): Promise<void> => {
		this.isStarting = true;
		await this.#run(commands.startWithEmptyLibrary);
		if (this.error) this.isStarting = false;
	};

	#look = (ask: () => Promise<LibraryState>) =>
		this.#run(async () => {
			const { problem, start } = await ask();
			this.problem = problem;
			this.#start = start;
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

export const recovery = new Recovery();
