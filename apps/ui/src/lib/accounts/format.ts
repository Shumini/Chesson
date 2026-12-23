/** The words for accounts and their syncs. */

import type {
	AccountDto_Serialize as Account,
	FiltersDto_Serialize as Filters,
	SiteDto as Site,
	SyncReportDto_Serialize as SyncReport
} from '#lib/bindings.ts';
import { formatDate, formatSource, SPEEDS } from '#lib/library/format.ts';
import { counts, formatNumber, games } from '#lib/library/report.ts';

export type { Account, Filters, SyncReport };

export const NO_FILTERS: Filters = { speeds: [], rated: null, from: null, to: null };

/** A report without the list of problems. */
type Counts = Omit<SyncReport, 'problems'>;

const MINUTE = 60_000;
const ago = new Intl.RelativeTimeFormat('en', { numeric: 'always' });

/** `5 minutes ago`, for a time that has passed. */
export function formatAgo(time: number, now: number): string {
	const minutes = Math.floor((now - time) / MINUTE);
	if (minutes < 1) return 'just now';
	if (minutes < 60) return ago.format(-minutes, 'minute');
	const hours = Math.floor(minutes / 60);
	return hours < 24 ? ago.format(-hours, 'hour') : ago.format(-Math.floor(hours / 24), 'day');
}

/** How far a sync is, such as `240 games so far, month 3 of 120`. */
export function syncProgress(site: Site, report: Counts, now: number): string {
	if (report.waitingUntil !== null) {
		const seconds = Math.max(0, Math.ceil((report.waitingUntil - now) / 1000));
		return `Waiting ${formatNumber(seconds)} s for ${formatSource(site)}`;
	}
	const imported = report.totals.stored + report.totals.continued;
	const soFar = imported > 0 ? `${games(imported)} so far` : 'Fetching games';
	if (report.of === null || report.of === 0) return soFar;
	const done = Math.min(report.done, report.of);
	return site === 'chesscom'
		? `${soFar}, month ${formatNumber(Math.min(done + 1, report.of))} of ${formatNumber(report.of)}`
		: `${soFar}, ${formatNumber(done)} of ${formatNumber(report.of)} read`;
}

/** What is going on with an account, in one line. */
export function status(account: Account, now: number): string {
	const { sync, syncedAt } = account;
	switch (sync.kind) {
		case 'queued':
			return 'Waiting for its turn';
		case 'running':
			return syncProgress(account.site, sync.report, now);
		case 'paused':
			return 'Paused';
		case 'failed':
			return sync.reason;
		default:
			return syncedAt === null ? 'Not synced yet' : `Checked ${formatAgo(syncedAt, now)}`;
	}
}

/** One line, such as `1,240 games imported, 3 skipped`. */
export const syncSummary = (report: Counts): string => counts(report.totals, report.filtered);

/** Why games were skipped, a line for each reason. */
export function skipped({ totals, filtered }: SyncReport): string[] {
	return [
		...(filtered > 0 ? [`${games(filtered)} left out by your filters`] : []),
		...(totals.variants > 0 ? [`${games(totals.variants)} of a chess variant`] : []),
		...(totals.broken > 0 ? [`${games(totals.broken)} that could not be read`] : [])
	];
}

/** The outcome of a sync, as text to paste into an email or an issue. */
export function syncReportText(account: Account, report: SyncReport): string {
	return [
		`${formatSource(account.site)}: ${syncSummary(report)}`,
		...skipped(report),
		...report.problems.map(({ what, reason }) => (what ? `${what}: ${reason}` : reason))
	].join('\n');
}

const list = new Intl.ListFormat('en', { type: 'conjunction' });

/** Which games of an account are fetched, such as `Rapid and Blitz, rated, from 1 Dec 2026`. Empty for all of them. */
export function filtersText({ speeds, rated, from, to }: Filters): string {
	return [
		...(speeds.length > 0 ? [list.format(speeds.map((speed) => SPEEDS[speed]))] : []),
		...(rated === null ? [] : [rated ? 'rated' : 'casual']),
		...(from === null ? [] : [`from ${formatDate(from)}`]),
		...(to === null ? [] : [`until ${formatDate(to)}`])
	].join(', ');
}
