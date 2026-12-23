/** The import that runs in Rust, as the pages see it. */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type ImportEvent_Serialize as ImportEvent,
	type ImportStateDto_Serialize as ImportState,
	type RegularDto as Regular
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';
import { gameList } from './games.svelte.ts';
import { hasProblems } from './report.ts';

/** One for the whole app: Rust runs one import at a time and tells one page about it. */
class Imports {
	/** What Rust last said. */
	state = $state.raw<ImportState>({ kind: 'idle' });
	/** Files are being dragged over the window. */
	dragging = $state(false);
	/** The import window is open. An import goes on when it is closed. */
	open = $state(false);
	/** The players in the offer who are the person using the app. */
	mine = $state.raw<string[]>([]);
	/** Why the last request was refused. */
	error = $state<string | null>(null);

	/** Settles when the last mark is kept. */
	#marked = Promise.resolve();

	/** Starts listening. `onFinished` is called when an import ends while its window is closed. */
	watch(onFinished: (state: ImportState & { kind: 'done' }) => void): Promise<void> {
		return this.#run(() =>
			commands.watchImport(
				new Channel<ImportEvent>((event) => {
					switch (event.kind) {
						case 'dragging':
							this.dragging = event.data;
							break;
						case 'dropped':
							this.error = null;
							this.open = true;
							break;
						case 'refused':
							this.error = event.data;
							this.open = true;
							break;
						case 'state': {
							const before = this.state.kind;
							this.state = event.data;
							if (event.data.kind === 'ready') void this.#findMine(event.data.offer.regulars);
							if (event.data.kind === 'done' && before === 'importing' && !this.open) onFinished(event.data);
						}
					}
				})
			)
		);
	}

	/** Opens the window: to choose games, or on the import that is running or has ended with something to tell. */
	begin = () => {
		if (this.state.kind === 'done' && !hasProblems(this.state.report)) void this.cancel();
		this.open = true;
	};

	choose = (folder: boolean) => this.#run(() => commands.chooseImportFiles(folder));
	paste = (text: string) => this.#run(() => commands.offerImportText(text));
	start = () => this.#run(() => commands.startImport());
	cancel = () => this.#run(() => commands.cancelImport());

	/** Marks a player in the offer as the person using the app, or no longer. One after another, however fast. */
	mark = (name: string, mine: boolean) => {
		this.#marked = this.#marked.then(() => this.#run(() => this.#mark(name, mine)));
		return this.#marked;
	};

	async #mark(name: string, mine: boolean): Promise<void> {
		await commands.markMyName(name, mine);
		gameList.reload();
		if (this.state.kind !== 'ready') return;
		await this.#findMine(this.state.offer.regulars);
		// The name in the profile and those of the accounts stay the player's.
		if (!mine && this.error === null && this.mine.includes(name)) {
			this.error = m.profile_name_stays({ name });
		}
	}

	async #findMine(regulars: Regular[]): Promise<void> {
		if (regulars.length === 0) {
			this.mine = [];
			return;
		}
		await this.#run(async () => {
			this.mine = await commands.whichAreMine(regulars.map(({ name }) => name));
		});
	}

	/** Closes the window. A running import goes on; anything else is dropped. */
	close = () => {
		this.open = false;
		this.error = null;
		if (this.state.kind !== 'importing' && this.state.kind !== 'idle') void this.cancel();
	};

	async #run(command: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await command();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const imports = new Imports();
