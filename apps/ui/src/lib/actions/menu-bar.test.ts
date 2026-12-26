import { describe, expect, it } from 'vitest';
import { APP_NAME } from '#lib/app-name.ts';
import { destinations } from '#lib/shell/navigation.ts';
import { actionIds, catalogue, type ActionId } from './catalogue.ts';
import { keyLabels } from './keys.ts';
import { menuBar, type MenuItem } from './menu-bar.ts';

const shortcutOf = (id: ActionId) => catalogue[id].shortcut;
const menus = menuBar({ shortcutOf, enabled: (id) => id !== 'undo-move' });

type Action = Extract<MenuItem, { kind: 'action' }>;
const actionsIn = (items: readonly MenuItem[]): Action[] =>
	items.flatMap((item) =>
		item.kind === 'menu' ? actionsIn(item.items) : item.kind === 'action' ? [item] : []
	);
const actions = menus.flatMap(({ items }) => actionsIn(items));
const itemsOf = (label: string) => menus.find((menu) => menu.label === label)!.items;

// Verifies: FR-APP-17
describe('the menu bar', () => {
	it('has every action once, with its name and its shortcut', () => {
		expect(actions.map(({ id }) => id).toSorted()).toEqual(actionIds.toSorted());
		for (const { id, label, shortcut } of actions) {
			const { label: name, inGroup, group, shortcut: own } = catalogue[id as ActionId];
			expect(label.startsWith(group === 'settings' ? inGroup! : name), id).toBe(true);
			if (own === undefined) expect(shortcut, id).toBeNull();
			// Either macOS writes the keys beside the name, or they are in the name.
			else expect(shortcut === own || label.endsWith(`(${keyLabels(own, true).join('')})`), id).toBe(true);
		}
	});

	it('has the standard menus with what a Mac user looks for in them', () => {
		expect(menus.map(({ label }) => label)).toEqual([
			APP_NAME,
			'File',
			'Edit',
			'View',
			'Moves',
			'Board and analysis',
			'Puzzles',
			'Window',
			'Help'
		]);
		expect(itemsOf(APP_NAME)).toContainEqual(
			expect.objectContaining({ label: 'Settings…', shortcut: 'Mod+,' })
		);
		expect(itemsOf('File')).toContainEqual(
			expect.objectContaining({ label: 'Import games…', shortcut: 'Mod+O' })
		);
		const tabs = destinations.filter(({ id }) => id !== 'settings');
		expect(actionsIn(itemsOf('View')).map(({ label }) => label)).toEqual(
			expect.arrayContaining(tabs.map(({ label }) => label))
		);
		expect(actionsIn(itemsOf('Help')).map(({ id }) => id)).toContain('show-shortcuts');
	});

	it('greys out what cannot be used now', () => {
		expect(actions.filter(({ enabled }) => !enabled).map(({ id }) => id)).toEqual(['undo-move']);
	});

	it('leaves single keys, and those of text fields, to the page', () => {
		const inMenu = Object.fromEntries(actions.map(({ id, shortcut }) => [id, shortcut]));
		expect(inMenu['flip-board']).toBeNull();
		expect(inMenu['undo-move']).toBeNull();
		expect(inMenu['next-move']).toBeNull();
		expect(inMenu['copy-fen']).toBe('Mod+Shift+C');
	});
});
