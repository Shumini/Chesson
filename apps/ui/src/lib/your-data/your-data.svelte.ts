/** Taking the data out of Chesson (FR-DAT-05), and deleting all of it (FR-DAT-06). Rust starts the app again to delete it. */

import { toast } from 'svelte-sonner';
import { commands, type ExportDto as ExportKind } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';

export type { ExportKind };

/** What is said once a file is saved. Without any game or attempt there is no file. */
const SAVED: Record<ExportKind, (count: number) => string> = {
	games: (count) => m.export_games_saved({ count }),
	gameStatistics: (count) => m.export_game_statistics_saved({ count }),
	puzzleStatistics: (count) => m.export_puzzle_statistics_saved({ count }),
	everything: () => m.export_everything_saved()
};

class YourData {
	/** What is being saved. */
	exporting = $state<ExportKind | null>(null);
	exportError = $state<string | null>(null);
	/** Whether the window that asks before everything is deleted is open. */
	isAsking = $state(false);
	isErasing = $state(false);
	eraseError = $state<string | null>(null);
	/** Why the Lichess token can't be deleted. The player can delete everything else. */
	tokenStays = $state<string | null>(null);

	/** Saves it where the player wants it. */
	export = async (what: ExportKind): Promise<void> => {
		if (this.exporting) return;
		this.exporting = what;
		this.exportError = null;
		try {
			const count = await commands.exportData(what);
			if (count === 0) toast.info(what === 'puzzleStatistics' ? m.export_no_attempts() : m.export_no_games());
			else if (count !== null) toast.success(SAVED[what](count));
		} catch (e) {
			this.exportError = messageOf(e);
		} finally {
			this.exporting = null;
		}
	};

	ask = () => {
		this.eraseError = null;
		this.tokenStays = null;
		this.isAsking = true;
	};

	close = () => {
		if (!this.isErasing) this.isAsking = false;
	};

	/** Deletes everything. If that works, the app ends. */
	erase = async (keepBackups: boolean): Promise<void> => {
		if (this.isErasing) return;
		this.isErasing = true;
		this.eraseError = null;
		try {
			const erased = await commands.eraseEverything(keepBackups, this.tokenStays !== null);
			if (erased.kind === 'restarting') return;
			this.tokenStays = erased.reason;
		} catch (e) {
			this.eraseError = messageOf(e);
		}
		this.isErasing = false;
	};
}

export const yourData = new YourData();
