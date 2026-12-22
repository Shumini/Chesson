import { expect, it } from 'vitest';
import { actionIds, catalogue } from './catalogue.ts';

// Verifies: FR-APP-05
it('gives every shortcut to one action only', () => {
	const shortcuts = actionIds
		.map((id) => catalogue[id].shortcut)
		.filter((shortcut) => shortcut !== undefined);
	expect(new Set(shortcuts).size).toBe(shortcuts.length);
});

it('keeps single keys away from text fields', () => {
	const single = actionIds.filter((id) => /^.$/.test(catalogue[id].shortcut ?? ''));
	expect(single.length).toBeGreaterThan(0);
	for (const id of single) expect(catalogue[id].where, id).toBeDefined();
});

it('gives every action a name of its own', () => {
	expect(new Set(actionIds.map((id) => catalogue[id].label)).size).toBe(actionIds.length);
});
