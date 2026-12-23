/** Everything a player can do by a shortcut or from the command palette (FR-APP-04, FR-APP-05). */

import { destinations, type Destination } from '#lib/shell/navigation.ts';
import { ariaShortcut } from './keys.ts';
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
	 * the key. `board`: only while the board has the focus, or something beside it with `data-board-keys`, because a single letter is easily pressed or spoken by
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
	| 'previous-move'
	| 'next-move'
	| 'first-move'
	| 'last-move'
	| 'previous-line'
	| 'next-line'
	| 'next-mistake'
	| 'back-to-game'
	| 'undo-move'
	| 'flip-board'
	| 'toggle-engine'
	| 'show-threat'
	| 'set-up'
	| 'reset-board'
	| 'save-analysis'
	| 'copy-fen'
	| 'copy-pgn'
	| 'save-board-png'
	| 'save-board-svg'
	| 'describe-position'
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
	'previous-move': {
		label: m.action_previous_move(),
		group: 'board',
		shortcut: 'ArrowLeft',
		where: 'outsideText',
		repeats: true
	},
	'next-move': {
		label: m.action_next_move(),
		group: 'board',
		shortcut: 'ArrowRight',
		where: 'outsideText',
		repeats: true
	},
	'first-move': {
		label: m.action_first_move(),
		group: 'board',
		shortcut: 'Home',
		where: 'outsideText',
		keywords: words(m.action_first_move_keywords())
	},
	'last-move': {
		label: m.action_last_move(),
		group: 'board',
		shortcut: 'End',
		where: 'outsideText',
		keywords: words(m.action_last_move_keywords())
	},
	'previous-line': {
		label: m.action_previous_line(),
		group: 'board',
		shortcut: 'ArrowUp',
		where: 'outsideText',
		keywords: words(m.action_line_keywords())
	},
	'next-line': {
		label: m.action_next_line(),
		group: 'board',
		shortcut: 'ArrowDown',
		where: 'outsideText',
		keywords: words(m.action_line_keywords())
	},
	'next-mistake': {
		label: m.action_next_mistake(),
		group: 'board',
		shortcut: 'N',
		where: 'board',
		keywords: words(m.action_next_mistake_keywords())
	},
	'back-to-game': {
		label: m.action_back_to_game(),
		group: 'board',
		shortcut: 'B',
		where: 'board',
		keywords: words(m.action_back_to_game_keywords())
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
	'toggle-engine': {
		label: m.action_toggle_engine(),
		group: 'board',
		shortcut: 'E',
		where: 'board',
		keywords: words(m.action_toggle_engine_keywords())
	},
	'show-threat': {
		label: m.action_show_threat(),
		group: 'board',
		shortcut: 'X',
		where: 'board'
	},
	'set-up': {
		label: m.action_set_up(),
		group: 'board',
		keywords: words(m.action_set_up_keywords())
	},
	'reset-board': {
		label: m.action_reset_board(),
		group: 'board',
		keywords: words(m.action_reset_board_keywords())
	},
	'save-analysis': {
		label: m.action_save_analysis(),
		group: 'board',
		shortcut: 'Mod+S',
		keywords: words(m.action_save_analysis_keywords())
	},
	'copy-fen': {
		label: m.action_copy_fen(),
		group: 'board',
		shortcut: 'Mod+Shift+C'
	},
	'copy-pgn': { label: m.action_copy_pgn(), group: 'board' },
	'save-board-png': {
		label: m.action_save_board_png(),
		group: 'board',
		keywords: words(m.action_save_board_keywords())
	},
	'save-board-svg': {
		label: m.action_save_board_svg(),
		group: 'board',
		keywords: words(m.action_save_board_keywords())
	},
	'describe-position': {
		label: m.action_describe_position(),
		group: 'board',
		shortcut: 'D',
		where: 'board',
		keywords: words(m.action_describe_position_keywords())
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

/** For `aria-keyshortcuts`, of an action that has a shortcut. */
export const shortcutOf = (id: ActionId): string => ariaShortcut(catalogue[id].shortcut!);

export const actionIds = Object.keys(catalogue) as ActionId[];

/** The keys of the board itself. `Chessboard.svelte` handles them. */
export const boardKeys: readonly { label: string; keys: string[] }[] = [
	{ label: m.action_board_move_focus(), keys: ['←', '↑', '↓', '→'] },
	{ label: m.action_board_row_ends(), keys: [m.key_home(), m.key_end()] },
	{ label: m.action_board_pick_up(), keys: [m.key_enter(), m.key_space()] },
	{ label: m.action_board_put_back(), keys: [m.key_escape()] }
];
