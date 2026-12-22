/** The import that runs in Rust, as the pages see it. */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type AppError,
	type ImportEvent_Serialize as ImportEvent,
	type ImportStateDto_Serialize as ImportState
} from '#lib/bindings.ts';
import { hasProblems } from './report.ts';

/** The message of an error that a command threw. */
export function messageOf(e: unknown): string {
	const appError = e as Partial<AppError>;
	return typeof appError?.message === 'string' ? appError.message : String(e);
}

/** One for the whole app: Rust runs one import at a time and tells one page about it. */
class Imports {
	/** What Rust last said. */
	state = $state.raw<ImportState>({ kind: 'idle' });
	/** Files are being dragged over the window. */
	dragging = $state(false);
	/** The import window is open. An import goes on when it is closed. */
	open = $state(false);
	/** Why the last request was refused. */
	error = $state<string | null>(null);

	/** Starts listening. `onFinished` is called when an import ends while its window is closed. */
	watch(onFinished: (state: ImportState & { kind: 'done' }) => void): Promise<void> {
		return this.#run(() =>
			commands.watchImport(
				new Channel<ImportEvent>((event) => {
					switch (event.kind) {
						case 'dragging':
							this.dragging = event.data;
							break;
						case 'refused':
							this.error = event.data;
							this.open = true;
							break;
						case 'state': {
							const before = this.state.kind;
							this.state = event.data;
							// Dropped files open the window by themselves.
							if (event.data.kind === 'counting') this.open = true;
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
