/** Everything a player can do by a shortcut or from the command palette (FR-APP-04, FR-APP-05). */

import { destinations, type Destination } from '#lib/shell/navigation.ts';
import { m } from '#lib/paraglide/messages.js';

export type Group = 'goTo' | 'games' | 'board' | 'app';

/** The names of the groups. */
export const GROUPS: Record<Group, string> = {
	goTo: m.action_group_go_to(),
	games: m.action_group_games(),
	board: m.action_group_board(),
	app: m.action_group_app()
};

export interface ActionInfo {
	label: string;
	group: Group;
	/** See `keys.ts`. */
	shortcut?: string;
	/**
	 * Where the shortcut works. Normally everywhere. `outsideText`: not where text is typed, which has its own use for
	 * the key. `board`: only while the board has the focus, because a single letter is easily pressed or spoken by
	 * accident (WCAG 2.1.4).
	 */
	where?: 'outsideText' | 'board';
	/** Holding the keys down does it again and again. */
	repeats?: true;
	/** Other words to find it by. */
	keywords?: string[];
}

export type ActionId =
	| `go-${Destination['id']}`
	| 'import-games'
	| 'add-account'
	| 'sync-accounts'
	| 'undo-move'
	| 'flip-board'
	| 'reset-board'
	| 'copy-fen'
	| 'show-jobs'
	| 'show-commands'
	| 'show-shortcuts';

const goTo = Object.fromEntries(
	destinations.map(({ id, label, shortcut }) => [`go-${id}`, { label, group: 'goTo', shortcut }])
) as Record<`go-${Destination['id']}`, ActionInfo>;

/** A message with search words, which a translation may have more or fewer of. */
const words = (message: string): string[] => message.split(' ');

/** In the order in which they are shown. */
export const catalogue: Readonly<Record<ActionId, ActionInfo>> = {
	...goTo,
	'import-games': {
		label: m.action_import_games(),
		group: 'games',
		shortcut: 'Mod+O',
		keywords: words(m.action_import_games_keywords())
	},
	'add-account': {
		label: m.action_add_account(),
		group: 'games',
		keywords: words(m.action_add_account_keywords())
	},
	'sync-accounts': {
		label: m.action_sync_accounts(),
		group: 'games',
		keywords: words(m.action_sync_accounts_keywords())
	},
	'undo-move': {
		label: m.action_undo_move(),
		group: 'board',
		shortcut: 'Mod+Z',
		where: 'outsideText',
		repeats: true,
		keywords: words(m.action_undo_move_keywords())
	},
	'flip-board': {
		label: m.action_flip_board(),
		group: 'board',
		shortcut: 'F',
		where: 'board',
		keywords: words(m.action_flip_board_keywords())
	},
	'reset-board': {
		label: m.action_reset_board(),
		group: 'board',
		keywords: words(m.action_reset_board_keywords())
	},
	'copy-fen': {
		label: m.action_copy_fen(),
		group: 'board',
		shortcut: 'Mod+Shift+C'
	},
	'show-jobs': {
		label: m.action_show_jobs(),
		group: 'app',
		keywords: words(m.action_show_jobs_keywords())
	},
	'show-commands': { label: m.action_show_commands(), group: 'app', shortcut: 'Mod+K' },
	'show-shortcuts': {
		label: m.action_show_shortcuts(),
		group: 'app',
		shortcut: '?',
		where: 'outsideText',
		keywords: words(m.action_show_shortcuts_keywords())
	}
};

export const actionIds = Object.keys(catalogue) as ActionId[];

/** The keys of the board itself. `Chessboard.svelte` handles them. */
export const boardKeys: readonly { label: string; keys: string[] }[] = [
	{ label: m.action_board_move_focus(), keys: ['←', '↑', '↓', '→'] },
	{ label: m.action_board_row_ends(), keys: [m.key_home(), m.key_end()] },
	{ label: m.action_board_pick_up(), keys: [m.key_enter(), m.key_space()] },
	{ label: m.action_board_put_back(), keys: [m.key_escape()] }
];
