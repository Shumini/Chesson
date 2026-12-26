import { expect, it } from 'vitest';
import { GameSelection } from './selection.svelte.ts';

const blitz = { player: 'anna', speed: 'blitz', pace: null, outcome: null } as const;

// Verifies: FR-REV-11
it('chooses games one by one', () => {
	const selection = new GameSelection();
	selection.start();
	for (const id of [3, 5, 7, 5]) selection.toggle(id);
	expect([3, 5, 7].map((id) => selection.has(id))).toEqual([true, false, true]);
	expect(selection.count(100)).toBe(2);
	// Those stay when other filters are chosen, to find more.
	selection.forgetAll();
	expect(selection.of(blitz)).toEqual({ kind: 'games', ids: [3, 7] });
	selection.stop();
	expect([selection.active, selection.count(100)]).toEqual([false, 0]);
});

// Verifies: FR-REV-11
it('chooses all that match, without those that the player takes out', () => {
	const selection = new GameSelection();
	selection.toggle(3);
	selection.selectAll();
	selection.toggle(5);
	expect([3, 5, 7].map((id) => selection.has(id))).toEqual([true, false, true]);
	expect(selection.count(100)).toBe(99);
	expect(selection.of({ ...blitz })).toEqual({ kind: 'matching', filter: blitz, except: [5] });
	// They were all games of another filter.
	selection.forgetAll();
	expect([selection.count(100), selection.has(7)]).toEqual([0, false]);
});
