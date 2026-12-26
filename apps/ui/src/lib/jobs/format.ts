/** The words for the jobs in the background (FR-APP-07). */

import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
import { syncProgress, syncSummary, waitsFor } from '#lib/accounts/format.ts';
import { counts } from '#lib/library/report.ts';
import { formatBytes, joined } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import { PACKS } from '#lib/puzzles/format.ts';

export type { Job };

/** `about 5 minutes left`. Rounded, because the speed changes all the time. */
export function timeLeft(seconds: number): string {
	if (seconds < 60) return m.jobs_less_than_a_minute();
	const minutes = Math.round(seconds / 60);
	if (minutes < 60) return m.jobs_minutes_left({ minutes });
	const hours = Math.round(minutes / 60);
	return hours < 48 ? m.jobs_hours_left({ hours }) : m.jobs_days_left({ days: Math.round(hours / 24) });
}

/** What a job works on, such as `club.pgn and 2 more`. `account` is the name of the account of a sync. */
export function title({ work }: Job, account: string | undefined): string {
	if (work.kind === 'review') return m.jobs_reviews();
	if (work.kind === 'download') return PACKS[work.pack];
	if (work.kind === 'sync') return account ?? m.jobs_removed_account();
	const [first] = work.offer.names;
	const more = work.offer.fileCount - 1;
	if (first === undefined) return m.jobs_pasted_games();
	return more > 0 ? m.common_count_and_more({ names: first, count: more }) : first;
}

/** The player can hold this work up by having the app offline. */
const needsNetwork = ({ work }: Job): boolean => work.kind === 'sync' || work.kind === 'download';

/** How far a download is, such as `12 MB of 22 MB`. */
function downloadProgress(waitingUntil: number | null, progress: Job['progress'], now: number): string {
	if (waitingUntil !== null)
		return m.puzzles_waiting({ seconds: Math.max(0, Math.ceil((waitingUntil - now) / 1000)) });
	return progress
		? m.puzzles_downloaded_of({ done: formatBytes(progress.done), size: formatBytes(progress.of) })
		: m.puzzles_download_starts();
}

/** What a job is doing, or what came of it. `offline`: the player has the app offline, which a file doesn't need. */
export function status(job: Job, now: number, offline = false): string {
	const { work, state, progress, secondsLeft } = job;
	switch (state.kind) {
		case 'queued':
			return waitsFor(offline && needsNetwork(job));
		case 'paused':
			return progress
				? m.jobs_paused_at({ percent: Math.round((100 * progress.done) / progress.of) })
				: m.common_paused();
		case 'done':
			switch (work.kind) {
				case 'review':
					return m.jobs_reviewed({ count: work.done });
				case 'download':
					return m.puzzles_ready();
				case 'sync':
					return syncSummary(work.report);
				case 'import':
					return counts(work.totals);
			}
		case 'failed':
			return state.reason;
		case 'cancelled':
			return m.jobs_cancelled();
	}
	const soFar = soFarOf(job, now);
	return secondsLeft === null || waitsForSite(work) ? soFar : joined([soFar, timeLeft(secondsLeft)]);
}

const waitsForSite = (work: Job['work']): boolean =>
	(work.kind === 'sync' && work.report.waitingUntil !== null) ||
	(work.kind === 'download' && work.waitingUntil !== null);

/** How far a job is that runs. */
function soFarOf({ work, progress }: Job, now: number): string {
	switch (work.kind) {
		case 'review':
			return m.jobs_reviewed_of({ done: work.done, count: work.of });
		case 'download':
			return downloadProgress(work.waitingUntil, progress, now);
		case 'sync':
			return syncProgress(work.site, work.report, now);
		case 'import':
			return m.import_read_of({ read: work.totals.read, count: work.offer.games });
	}
}

/** What the navigation shows about the jobs. */
export type Activity = 'failed' | 'running' | 'paused';

/** The most pressing thing about the jobs, or `null` when all are done. What needs the network is as good as paused while offline. */
export function activity(jobs: readonly Job[], offline = false): Activity | null {
	const waits = (job: Job) => offline && needsNetwork(job) && job.state.kind === 'queued';
	const kinds = new Set(jobs.map((job) => (waits(job) ? 'paused' : job.state.kind)));
	if (kinds.has('failed')) return 'failed';
	if (kinds.has('running') || kinds.has('queued')) return 'running';
	return kinds.has('paused') ? 'paused' : null;
}

/** The steps in which the navigation shows the progress. Each one has the page drawn again. */
const STEP = 5;

/** How much of the jobs that run is done, in percent and in steps, or `null` while that can't be told. */
export function percentDone(jobs: readonly Job[]): number | null {
	const shares = jobs
		.filter(({ state }) => state.kind === 'running')
		.flatMap(({ progress }) => (progress && progress.of > 0 ? [progress.done / progress.of] : []));
	if (shares.length === 0) return null;
	const mean = shares.reduce((sum, share) => sum + share, 0) / shares.length;
	return STEP * Math.floor((100 * Math.min(mean, 1)) / STEP);
}
