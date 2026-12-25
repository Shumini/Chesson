import { expect, it } from 'vitest';
import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
import { packsOf, type InstalledPack, type PackOffer } from './format.ts';

const starter: InstalledPack = { pack: 'starter', version: '2026-12-01', puzzles: 300_000, bytes: 85 };
const offer: PackOffer = { ...starter, downloadBytes: 22 };
const full: PackOffer = { ...offer, pack: 'full' };
const download = (state: Job['state']): Job => ({
	id: 1,
	work: { kind: 'download', pack: 'starter', waitingUntil: null },
	state,
	progress: null,
	secondsLeft: null
});

// Verifies: FR-DAT-02
it('lists the packs that are there, offered or on their way', () => {
	expect(packsOf([], [], [])).toEqual([]);
	expect(packsOf([], [full, offer], [])).toEqual([
		{ name: 'starter', installed: null, offer, job: null },
		{ name: 'full', installed: null, offer: full, job: null }
	]);
	const running = download({ kind: 'running' });
	expect(packsOf([], [], [running])).toEqual([
		{ name: 'starter', installed: null, offer: null, job: running }
	]);
});

it('offers an update only to a newer version', () => {
	const offered = (version: string) => packsOf([starter], [{ ...offer, version }], [])[0]?.offer?.version;
	expect(offered('2026-11-01')).toBeUndefined();
	expect(offered('2026-12-01')).toBeUndefined();
	expect(offered('2027-01-02')).toBe('2027-01-02');
});

it('forgets a download that is over, but not one that can be tried again', () => {
	const job = (state: Job['state']) => packsOf([starter], [], [download(state)])[0]?.job;
	expect(job({ kind: 'done' })).toBeNull();
	expect(job({ kind: 'cancelled' })).toBeNull();
	expect(job({ kind: 'failed', reason: 'The disk is full.' })).not.toBeNull();
});
