import { describe, expect, it } from 'vitest';
import { addedSince, hasEnded } from './accounts.svelte.ts';
import {
	filtersText,
	formatAgo,
	NO_FILTERS,
	status,
	syncReportText,
	syncSummary,
	type Account,
	type SyncReport
} from './format.ts';

const NOW = Date.UTC(2026, 11, 22, 12);
const MINUTE = 60_000;

const report = (rest: Partial<SyncReport> = {}): SyncReport => ({
	totals: { read: 0, stored: 0, continued: 0, alreadyPresent: 0, variants: 0, broken: 0 },
	filtered: 0,
	problems: [],
	done: 0,
	of: null,
	waitingUntil: null,
	...rest
});
const totals = { ...report().totals, stored: 240 };

const account = (rest: Partial<Account> = {}): Account => ({
	id: 1,
	site: 'chesscom',
	name: 'Ann',
	filters: NO_FILTERS,
	syncedAt: null,
	sync: { kind: 'none' },
	ended: null,
	...rest
});

describe('account', () => {
	it('says how long ago', () => {
		expect(formatAgo(NOW - 59_000, NOW)).toBe('just now');
		expect(formatAgo(NOW + 5000, NOW)).toBe('just now');
		expect(formatAgo(NOW - MINUTE, NOW)).toBe('1 minute ago');
		expect(formatAgo(NOW - 150 * MINUTE, NOW)).toBe('2 hours ago');
		expect(formatAgo(NOW - 50 * 60 * MINUTE, NOW)).toBe('2 days ago');
	});

	// Verifies: FR-IMP-11, UF-02
	it('says what it is doing', () => {
		const running = (rest: Partial<SyncReport>, site: Account['site'] = 'chesscom') =>
			status(account({ site, sync: { kind: 'running', report: report(rest) } }), NOW);
		expect(status(account(), NOW)).toBe('Not synced yet');
		expect(status(account({ syncedAt: NOW - 5 * MINUTE }), NOW)).toBe('Checked 5 minutes ago');
		expect(status(account({ sync: { kind: 'queued' } }), NOW)).toBe('Waiting for its turn');
		expect(status(account({ sync: { kind: 'queued' } }), NOW, true)).toBe(
			'Waiting until you turn off Stay offline'
		);
		expect(running({})).toBe('Fetching games');
		expect(running({ totals, done: 2, of: 120 })).toBe('240 games so far, month 3 of 120');
		expect(running({ totals, done: 120, of: 120 })).toBe('240 games so far, month 120 of 120');
		expect(running({ totals, done: 300, of: 1000 }, 'lichess')).toBe('240 games so far, 300 of 1,000 read');
		expect(running({ totals, waitingUntil: NOW + 60_000 })).toBe('Waiting 60 s for Chess.com');
		expect(running({ waitingUntil: NOW - 1 }, 'lichess')).toBe('Waiting 0 s for Lichess');
	});

	// Verifies: FR-IMP-05
	it('counts what the filters left out as skipped', () => {
		const filtered = report({ totals: { ...totals, broken: 1 }, filtered: 60 });
		expect(syncSummary(filtered)).toBe('240 games imported, 61 skipped');
		const problems = [{ what: 'https://lichess.org/a', reason: 'No moves.' }];
		expect(syncReportText(account({ site: 'lichess' }), { ...filtered, problems })).toBe(
			[
				'Lichess: 240 games imported, 61 skipped',
				'60 games left out by your filters',
				'1 game that could not be read',
				'https://lichess.org/a: No moves.'
			].join('\n')
		);
	});

	it('names its filters', () => {
		expect(filtersText(NO_FILTERS)).toBe('');
		expect(
			filtersText({ speeds: ['blitz', 'rapid'], rated: true, from: '2026-12-01', to: '2026-12-31' })
		).toBe('Blitz and Rapid, rated, from 1 Dec 2026, until 31 Dec 2026');
		expect(filtersText({ ...NO_FILTERS, rated: false })).toBe('casual');
	});

	// Verifies: UF-02
	it('tells whether a sync has brought games', () => {
		const running = (stored: number) =>
			account({ sync: { kind: 'running', report: report({ totals: { ...totals, stored } }) } });
		expect(addedSince(undefined, running(0))).toBe('none');
		expect(addedSince(running(0), running(50))).toBe('some');
		expect(addedSince(running(50), running(50))).toBe('none');
		expect(
			addedSince(
				running(50),
				account({ ended: 1, sync: { kind: 'done', report: report({ totals: { ...totals, stored: 60 } }) } })
			)
		).toBe('all');
		expect(addedSince(running(50), account())).toBe('all');
		expect(addedSince(running(50), account({ sync: { kind: 'queued' } }))).toBe('all');
		expect(addedSince(account(), account({ sync: { kind: 'queued' } }))).toBe('none');
	});

	it('tells a sync that has ended from the one before', () => {
		const queued = account({ sync: { kind: 'queued' } });
		const done = account({
			ended: 5,
			sync: { kind: 'done', report: report({ totals: { ...totals, stored: 60 } }) }
		});
		const failed = account({ ended: 6, sync: { kind: 'failed', reason: 'No.', report: report() } });
		expect(hasEnded(undefined, queued)).toBe(false);
		expect(hasEnded(undefined, done)).toBe(true);
		expect(hasEnded(done, done)).toBe(false);
		expect(hasEnded(done, { ...queued, ended: 5 })).toBe(false);
		expect(hasEnded(queued, failed)).toBe(true);
		// It fails again, for the same reason.
		expect(hasEnded(failed, { ...failed, ended: 7 })).toBe(true);
		// The app was started again since it failed.
		expect(hasEnded(undefined, { ...failed, ended: null })).toBe(false);
	});
});
