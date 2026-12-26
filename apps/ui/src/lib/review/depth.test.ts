import { describe, expect, it } from 'vitest';
import type { Job } from '#lib/jobs/format.ts';
import { deeperStatus, duration, effortName } from './depth.ts';

// Verifies: FR-REV-10
it('names how deep a review went', () => {
	expect(effortName({ kind: 'depth', value: 22 })).toBe('Depth 22');
	expect(effortName({ kind: 'seconds', value: 1 })).toBe('1 second per position');
	expect(effortName({ kind: 'seconds', value: 10 })).toBe('10 seconds per position');
});

it.each([
	[0, 'less than a minute'],
	[29, 'less than a minute'],
	[60, 'about 1 minute'],
	[330, 'about 6 minutes'],
	[5340, 'about 89 minutes'],
	[5400, 'about 2 hours'],
	[170_000, 'about 47 hours'],
	[180_000, 'about 2 days']
])('rounds %i seconds to %s', (seconds, text) => {
	expect(duration(seconds)).toBe(text);
});

// Verifies: FR-REV-10
describe('how far a deep review is', () => {
	const job = (state: Job['state'], pass: 'quick' | 'deep' = 'deep'): Job => ({
		id: 1,
		work: { kind: 'review', done: 0, of: 2, now: { game: 7, pass, percent: 34 } },
		state,
		progress: null,
		secondsLeft: null
	});

	it('gives the percent of this game only', () => {
		expect(deeperStatus(7, job({ kind: 'running' }))).toBe('Deeper, 34%');
		expect(deeperStatus(8, job({ kind: 'running' }))).toBe('Deeper, waiting');
		expect(deeperStatus(7, job({ kind: 'running' }, 'quick'))).toBe('Deeper, waiting');
		expect(deeperStatus(7, undefined)).toBe('Deeper, waiting');
	});

	it('says that it stands still', () => {
		expect(deeperStatus(7, job({ kind: 'paused' }))).toBe('Deeper, paused');
		expect(deeperStatus(7, job({ kind: 'failed', reason: 'The disk is full.' }))).toBe('Deeper, stopped');
	});
});
