/** The backups of the library, and restoring one (FR-DAT-03, FR-DAT-04). Rust starts the app again to restore. */

import { toast } from 'svelte-sonner';
import {
	commands,
	type BackupDto_Serialize as Backup,
	type BackupsDto_Serialize as BackupList,
	type OfferedBackupDto_Serialize as OfferedBackup
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';

export type { Backup, BackupList, OfferedBackup };

class Backups {
	/** The ones that Chesson made by itself. `null` until they are read. */
	made = $state.raw<BackupList | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);
	isSaving = $state(false);
	/** The one that the player looks at before they restore it. */
	offered = $state.raw<OfferedBackup | null>(null);
	/** Why it could not be restored. */
	restoreError = $state<string | null>(null);
	isRestoring = $state(false);

	load = () => this.#run(async () => void (this.made = await commands.backups()));

	/** Saves one where the player wants it. */
	save = () =>
		this.#run(async () => {
			this.isSaving = true;
			try {
				if (await commands.backUpNow()) toast.success(m.backup_saved());
			} finally {
				this.isSaving = false;
			}
		});

	/** Lets the player choose a file, and shows what is in it. */
	choose = () => this.#run(async () => this.#offer(await commands.chooseBackup()));

	/** Shows what is in a backup that Chesson made. */
	look = (backup: Backup) => this.#run(async () => this.#offer(await commands.lookAtBackup(backup.name)));

	close = () => {
		if (!this.isRestoring) this.offered = null;
	};

	/** Restores the one that is offered. If that works, the app ends. */
	restore = async (): Promise<void> => {
		if (!this.offered || this.isRestoring) return;
		this.isRestoring = true;
		this.restoreError = null;
		try {
			await commands.restoreBackup(this.offered.id);
		} catch (e) {
			this.restoreError = messageOf(e);
			this.isRestoring = false;
		}
	};

	#offer(backup: OfferedBackup | null): void {
		this.restoreError = null;
		this.offered = backup;
	}

	async #run(work: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const backups = new Backups();
