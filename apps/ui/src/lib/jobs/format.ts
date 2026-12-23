/** The words for the jobs in the background (FR-APP-07). */

import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
import { syncProgress, syncSummary } from '#lib/accounts/format.ts';
import { counts, formatNumber, games } from '#lib/library/report.ts';

export type { Job };

const unit = (name: string) =>
	new Intl.NumberFormat('en', { style: 'unit', unit: name, unitDisplay: 'long' });
const minutesText = unit('minute');
const hoursText = unit('hour');

/** `about 5 minutes left`. Rounded, because the speed changes all the time. */
export function timeLeft(seconds: number): string {
	if (seconds < 60) return 'less than a minute left';
	const minutes = Math.round(seconds / 60);
	return `about ${minutes < 60 ? minutesText.format(minutes) : hoursText.format(Math.round(minutes / 60))} left`;
}

/** What a job works on, such as `club.pgn and 2 more`. `account` is the name of the account of a sync. */
export function title({ work }: Job, account: string | undefined): string {
	if (work.kind === 'sync') return account ?? 'Removed account';
	const [first] = work.offer.names;
	const more = work.offer.fileCount - 1;
	if (first === undefined) return 'Pasted games';
	return more > 0 ? `${first} and ${formatNumber(more)} more` : first;
}

/** What a job is doing, or what came of it. */
export function status(job: Job, now: number): string {
	const { work, state, progress, secondsLeft } = job;
	switch (state.kind) {
		case 'queued':
			return 'Waiting for its turn';
		case 'paused':
			return progress ? `Paused at ${Math.round((100 * progress.done) / progress.of)}%` : 'Paused';
		case 'done':
			return work.kind === 'sync' ? syncSummary(work.report) : counts(work.totals);
		case 'failed':
			return state.reason;
		case 'cancelled':
			return 'Cancelled';
	}
	const isWaiting = work.kind === 'sync' && work.report.waitingUntil !== null;
	const soFar =
		work.kind === 'sync'
			? syncProgress(work.site, work.report, now)
			: `${formatNumber(work.totals.read)} of ${games(work.offer.games)}`;
	return secondsLeft === null || isWaiting ? soFar : `${soFar}, ${timeLeft(secondsLeft)}`;
}

/** What the navigation shows about the jobs. */
export type Activity = 'failed' | 'running' | 'paused';

/** The most pressing thing about the jobs, or `null` when all are done. */
export function activity(jobs: readonly Job[]): Activity | null {
	const kinds = new Set(jobs.map((job) => job.state.kind));
	if (kinds.has('failed')) return 'failed';
	if (kinds.has('running') || kinds.has('queued')) return 'running';
	return kinds.has('paused') ? 'paused' : null;
}
