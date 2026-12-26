/** Backups for the stories. */

import type { Backup, OfferedBackup } from '#lib/backup/backups.svelte.ts';

/** 26 December 2026, 9:30 where the story is shown. */
const morning = new Date(2026, 11, 26, 9, 30).getTime();
const DAY = 86_400_000;

export const daily = (days: number, games: number): Backup => ({
	name: `library-${days}.sqlite`,
	kind: 'daily',
	contents: { madeAt: morning - days * DAY, appVersion: '0.1.0', games }
});

export const BEFORE_RESTORE: Backup = {
	name: 'before-restore.sqlite',
	kind: 'beforeRestore',
	contents: { madeAt: morning + 3_600_000, appVersion: '0.1.0', games: 1 }
};

export const BEFORE_ERASE: Backup = {
	name: 'before-erase.sqlite',
	kind: 'beforeErase',
	contents: { madeAt: morning - 9 * DAY, appVersion: '0.1.0', games: 902 }
};

export const OFFERED: OfferedBackup = { id: 1, contents: daily(0, 1156).contents, gamesNow: 1204 };
