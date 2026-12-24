/** The words for accounts and their syncs. */

import type {
	AccountDto_Serialize as Account,
	FiltersDto_Serialize as Filters,
	SiteDto as Site,
	SyncReportDto_Serialize as SyncReport,
	TokenDto as Token
} from '#lib/bindings.ts';
import { formatDate, formatSource, SPEEDS } from '#lib/library/format.ts';
import { counts } from '#lib/library/report.ts';
import { joined, listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type { Account, Filters, SyncReport, Token };

export const NO_FILTERS: Filters = { speeds: [], rated: null, from: null, to: null };

/** A report without the list of problems. */
type Counts = Omit<SyncReport, 'problems'>;

const MINUTE = 60_000;
const ago = new Intl.RelativeTimeFormat(getLocale(), { numeric: 'always' });

/** `5 minutes ago`, for a time that has passed. */
export function formatAgo(time: number, now: number): string {
	const minutes = Math.floor((now - time) / MINUTE);
	if (minutes < 1) return m.accounts_just_now();
	if (minutes < 60) return ago.format(-minutes, 'minute');
	const hours = Math.floor(minutes / 60);
	return hours < 24 ? ago.format(-hours, 'hour') : ago.format(-Math.floor(hours / 24), 'day');
}

/** How far a sync is, such as `240 games so far, month 3 of 120`. */
export function syncProgress(site: Site, report: Counts, now: number): string {
	if (report.waitingUntil !== null) {
		const seconds = Math.max(0, Math.ceil((report.waitingUntil - now) / 1000));
		return m.accounts_waiting_for({ seconds, site: formatSource(site) });
	}
	const imported = report.totals.stored + report.totals.continued;
	const soFar = imported > 0 ? m.accounts_games_so_far({ count: imported }) : m.accounts_fetching();
	if (report.of === null || report.of === 0) return soFar;
	const done = Math.min(report.done, report.of);
	return joined([
		soFar,
		site === 'chesscom'
			? m.accounts_month_of({ month: Math.min(done + 1, report.of), months: report.of })
			: m.accounts_read_of({ done, total: report.of })
	]);
}

/** What a sync waits for that hasn't started or was broken off: the network, if the player has the app offline. */
export const waitsFor = (offline: boolean): string =>
	offline ? m.common_waiting_for_network() : m.common_waiting_for_turn();

/** What is going on with an account, in one line. */
export function status(account: Account, now: number, offline = false): string {
	const { sync, syncedAt } = account;
	switch (sync.kind) {
		case 'queued':
			return waitsFor(offline);
		case 'running':
			return syncProgress(account.site, sync.report, now);
		case 'paused':
			return m.common_paused();
		case 'failed':
			return sync.reason;
		default:
			return syncedAt === null
				? m.accounts_not_synced()
				: m.accounts_checked({ ago: formatAgo(syncedAt, now) });
	}
}

/** One line, such as `1,240 games imported, 3 skipped`. */
export const syncSummary = (report: Counts): string => counts(report.totals, report.filtered);

/** `syncSummary` with the site before it. */
export const syncOutcome = (site: Site, report: Counts): string =>
	m.accounts_outcome({ site: formatSource(site), outcome: syncSummary(report) });

/** Why games were skipped, a line for each reason. */
export function skipped({ totals, filtered }: SyncReport): string[] {
	return [
		...(filtered > 0 ? [m.accounts_skipped_filters({ count: filtered })] : []),
		...(totals.variants > 0 ? [m.accounts_skipped_variants({ count: totals.variants })] : []),
		...(totals.broken > 0 ? [m.accounts_skipped_broken({ count: totals.broken })] : [])
	];
}

/** The outcome of a sync, as text to paste into an email or an issue. */
export function syncReportText(account: Account, report: SyncReport): string {
	return [
		syncOutcome(account.site, report),
		...skipped(report),
		...report.problems.map(({ what, reason }) =>
			what ? m.import_report_problem({ where: what, reason }) : reason
		)
	].join('\n');
}

/** Which games of an account are fetched, such as `Rapid and Blitz, rated, from 1 Dec 2026`. Empty for all of them. */
export function filtersText({ speeds, rated, from, to }: Filters): string {
	return joined([
		...(speeds.length > 0 ? [listed(speeds.map((speed) => SPEEDS[speed]))] : []),
		...(rated === null ? [] : [rated ? m.accounts_filter_rated() : m.accounts_filter_casual()]),
		...(from === null ? [] : [m.accounts_filter_from({ day: formatDate(from) })]),
		...(to === null ? [] : [m.accounts_filter_until({ day: formatDate(to) })])
	]);
}
