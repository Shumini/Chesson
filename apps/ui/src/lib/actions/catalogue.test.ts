import { expect, it } from 'vitest';
import { actionIds, catalogue } from './catalogue.ts';
import { isShortcut } from './keys.ts';

// Verifies: FR-APP-05
it('gives every shortcut to one action only', () => {
	const shortcuts = actionIds
		.map((id) => catalogue[id].shortcut)
		.filter((shortcut) => shortcut !== undefined);
	expect(new Set(shortcuts).size).toBe(shortcuts.length);
});

it('has only shortcuts that a player could choose as well', () => {
	for (const id of actionIds) {
		const { shortcut } = catalogue[id];
		if (shortcut !== undefined) expect(isShortcut(shortcut), id).toBe(true);
	}
});

it('gives every action a name of its own', () => {
	expect(new Set(actionIds.map((id) => catalogue[id].label)).size).toBe(actionIds.length);
});
