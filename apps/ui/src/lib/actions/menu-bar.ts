/** What is in the menu bar of a Mac (FR-APP-17): the standard menus, and every action of the catalogue. */

import { APP_NAME } from '#lib/app-name.ts';
import type { MenuDto as Menu, MenuItemDto as MenuItem, StandardItemDto as Standard } from '#lib/bindings.ts';
import { m } from '#lib/paraglide/messages.js';
import { catalogue, groups, GROUPS, type ActionId, type Group } from './catalogue.ts';
import { keyLabels, whereOf } from './keys.ts';

export type { Menu, MenuItem };

interface Now {
	/** The shortcut that an action has now. */
	shortcutOf: (id: ActionId) => string | undefined;
	/** Whether the action can be done now. */
	enabled: (id: ActionId) => boolean;
}

/** They ask for something first, which three dots say on a Mac. */
const ASKING: readonly ActionId[] = ['go-settings', 'import-games', 'add-account', 'report-problem'];

/**
 * The keys that the menu bar can listen for: they work everywhere in the app, and every keyboard has them. It would take
 * others away from text fields.
 */
const isForMenuBar = (shortcut: string) =>
	whereOf(shortcut) === 'everywhere' && /^Mod\+(Shift\+)?([A-Z0-9,.]|F\d+)$/.test(shortcut);

const app = APP_NAME;
const separator: MenuItem = { kind: 'separator' };
const standard = (item: Standard, label: string): MenuItem => ({ kind: 'standard', item, label });

const idsOf = (group: Group): readonly ActionId[] => groups.find((other) => other.group === group)!.ids;

export function menuBar({ shortcutOf, enabled }: Now): Menu[] {
	const action = (id: ActionId): MenuItem => {
		const { label: name, inGroup, group } = catalogue[id];
		const shortcut = shortcutOf(id);
		const isInMenuBar = shortcut !== undefined && isForMenuBar(shortcut);
		let label = group === 'settings' ? (inGroup ?? name) : name;
		if (ASKING.includes(id)) label = m.menu_opens_window({ label });
		// The page listens for the others, and the menu only shows them.
		if (shortcut !== undefined && !isInMenuBar) {
			label = m.menu_with_key({ label, keys: keyLabels(shortcut, true).join('') });
		}
		return { kind: 'action', id, label, shortcut: isInMenuBar ? shortcut : null, enabled: enabled(id) };
	};
	const all = (group: Group, except: readonly ActionId[] = []) =>
		idsOf(group)
			.filter((id) => !except.includes(id))
			.map(action);
	const menu = (label: string, items: MenuItem[], role: Menu['role'] = 'nothing'): Menu => ({
		label,
		role,
		items
	});

	return [
		menu(app, [
			standard('about', m.menu_about({ app })),
			separator,
			action('go-settings'),
			{ kind: 'menu', label: m.menu_settings_for(), items: all('settings') },
			separator,
			standard('services', m.menu_services()),
			separator,
			standard('hide', m.menu_hide({ app })),
			standard('hideOthers', m.menu_hide_others()),
			standard('showAll', m.menu_show_all()),
			separator,
			standard('quit', m.menu_quit({ app }))
		]),
		menu(m.menu_file(), [
			...all('games'),
			separator,
			action('save-analysis'),
			separator,
			standard('closeWindow', m.menu_close_window())
		]),
		menu(m.menu_edit(), [
			standard('undo', m.menu_undo()),
			standard('redo', m.menu_redo()),
			separator,
			standard('cut', m.menu_cut()),
			standard('copy', m.menu_copy()),
			standard('paste', m.menu_paste()),
			standard('selectAll', m.menu_select_all())
		]),
		menu(m.menu_view(), [
			...all('goTo', ['go-settings']),
			separator,
			action('show-jobs'),
			action('show-commands'),
			separator,
			standard('fullScreen', m.menu_full_screen())
		]),
		menu(GROUPS.moves, all('moves')),
		menu(GROUPS.board, all('board', ['save-analysis'])),
		menu(GROUPS.training, all('training')),
		menu(
			m.menu_window(),
			[
				standard('minimize', m.menu_minimize()),
				standard('zoom', m.menu_zoom()),
				separator,
				standard('bringAllToFront', m.menu_bring_all_to_front())
			],
			'window'
		),
		menu(m.help_title(), all('app', ['show-jobs', 'show-commands']), 'help')
	];
}
