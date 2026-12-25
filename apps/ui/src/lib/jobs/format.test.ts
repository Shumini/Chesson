import { describe, expect, it } from 'vitest';
import { activity, percentDone, status, timeLeft, title, type Job } from './format.ts';

const NOW = Date.UTC(2026, 11, 22, 12);
const totals = { read: 640, stored: 630, continued: 0, alreadyPresent: 7, variants: 2, broken: 1 };

const job = (changes: Partial<Job>, names = ['club.pgn']): Job => ({
	id: 1,
	work: {
		kind: 'import',
		offer: { names, fileCount: names.length, games: 1240, regulars: [], unreadable: [] },
		totals
	},
	state: { kind: 'running' },
	progress: { done: 640, of: 1240 },
	secondsLeft: null,
	...changes
});
const sync = (waitingUntil: number | null, changes: Partial<Job> = {}): Job =>
	job({
		work: {
			kind: 'sync',
			account: 1,
			site: 'chesscom',
			report: { totals, filtered: 4, done: 11, of: 60, waitingUntil }
		},
		...changes
	});
const download = (waitingUntil: number | null, changes: Partial<Job> = {}): Job =>
	job({ work: { kind: 'download', pack: 'starter', waitingUntil }, progress: null, ...changes });

it('rounds the time left', () => {
	expect([0, 59, 60, 89, 150, 3500, 9000].map(timeLeft)).toEqual([
		'less than a minute left',
		'less than a minute left',
		'about 1 minute left',
		'about 1 minute left',
		'about 3 minutes left',
		'about 58 minutes left',
		'about 3 hours left'
	]);
});

it('names a job by what it works on', () => {
	expect(title(job({}), undefined)).toBe('club.pgn');
	expect(title(job({}, ['a.pgn', 'b.pgn', 'c.pgn']), undefined)).toBe('a.pgn and 2 more');
	expect(title(job({}, []), undefined)).toBe('Pasted games');
	expect(title(sync(null), 'Anna')).toBe('Anna');
	expect(title(download(null), undefined)).toBe('Starter pack');
});

// Verifies: FR-APP-07
describe('status', () => {
	it('tells how far a job is and how long it takes', () => {
		expect(status(job({}), NOW)).toBe('640 of 1,240 games');
		expect(status(job({ secondsLeft: 125 }), NOW)).toBe('640 of 1,240 games, about 2 minutes left');
		expect(status(sync(null, { secondsLeft: 20 }), NOW)).toBe(
			'630 games so far, month 12 of 60, less than a minute left'
		);
		expect(status(sync(NOW + 30_000, { secondsLeft: 20 }), NOW)).toBe('Waiting 30 s for Chess.com');
	});

	it('tells how far a download is', () => {
		const progress = { done: 11_000_000, of: 22_000_000 };
		expect(status(download(null), NOW)).toBe('Starting the download');
		expect(status(download(null, { progress, secondsLeft: 20 }), NOW)).toBe(
			'11 MB of 22 MB, less than a minute left'
		);
		expect(status(download(NOW + 8000, { progress, secondsLeft: 20 }), NOW)).toBe('Waiting 8 s for GitHub');
		const queued = download(null, { state: { kind: 'queued' } });
		expect(status(queued, NOW, true)).toBe('Waiting until you turn off Stay offline');
		expect(activity([queued], true)).toBe('paused');
		expect(status(download(null, { state: { kind: 'done' } }), NOW)).toBe('Ready on this computer');
	});

	it('tells what came of a job, and why it failed', () => {
		expect(status(job({ state: { kind: 'queued' } }), NOW)).toBe('Waiting for its turn');
		// Offline holds up what comes from the network, and is no failure.
		expect(status(sync(null, { state: { kind: 'queued' } }), NOW, true)).toBe(
			'Waiting until you turn off Stay offline'
		);
		expect(status(job({ state: { kind: 'queued' } }), NOW, true)).toBe('Waiting for its turn');
		expect(status(job({ state: { kind: 'paused' } }), NOW)).toBe('Paused at 52%');
		expect(status(sync(null, { state: { kind: 'paused' }, progress: null }), NOW)).toBe('Paused');
		expect(status(job({ state: { kind: 'done' } }), NOW)).toBe(
			'630 games imported, 7 already in your library, 3 skipped'
		);
		expect(status(job({ state: { kind: 'failed', reason: 'The disk is full.' } }), NOW)).toBe(
			'The disk is full.'
		);
		expect(status(job({ state: { kind: 'cancelled' } }), NOW)).toBe('Cancelled');
	});
});

// Verifies: FR-APP-07
it('shows no work while a fetch waits for the network', () => {
	const sync = { kind: 'sync', site: 'lichess', name: 'Ann' } as unknown as Job['work'];
	const waiting = job({ work: sync, state: { kind: 'queued' } });
	expect(activity([waiting])).toBe('running');
	expect(activity([waiting], true)).toBe('paused');
	expect(activity([waiting, job({ state: { kind: 'queued' } })], true)).toBe('running');
});

it('shows a failure before anything else', () => {
	const of = (...kinds: ('done' | 'queued' | 'paused' | 'cancelled')[]) =>
		kinds.map((kind) => job({ state: { kind } }));
	expect(activity([])).toBeNull();
	expect(activity(of('done', 'cancelled'))).toBeNull();
	expect(activity(of('done', 'paused'))).toBe('paused');
	expect(activity(of('paused', 'queued'))).toBe('running');
	expect(activity([...of('queued'), job({ state: { kind: 'failed', reason: 'No.' } })])).toBe('failed');
});

// Verifies: FR-APP-07
it('tells how much of the running jobs is done, in steps of 5%', () => {
	const at = (done: number, of: number, kind: 'running' | 'paused' = 'running') =>
		job({ state: { kind }, progress: { done, of } });
	expect(percentDone([])).toBeNull();
	expect(percentDone([job({ progress: null })])).toBeNull();
	expect(percentDone([at(0, 0)])).toBeNull();
	expect(percentDone([at(49, 1000)])).toBe(0);
	expect(percentDone([at(13, 20)])).toBe(65);
	expect(percentDone([at(20, 20)])).toBe(100);
	// The mean of those that tell. One that is paused doesn't count.
	expect(percentDone([at(1, 2), at(1, 1), at(0, 9, 'paused'), job({ progress: null })])).toBe(75);
});
