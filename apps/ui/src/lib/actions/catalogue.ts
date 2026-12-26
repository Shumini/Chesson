/** Everything a player can do by a shortcut or from the command palette (FR-APP-04, FR-APP-05). */

import { sections, type SectionId } from '#lib/settings/sections.ts';
import { destinations, type Destination } from '#lib/shell/navigation.ts';
import { m } from '#lib/paraglide/messages.js';

export type Group = 'goTo' | 'games' | 'settings' | 'moves' | 'training' | 'board' | 'app';

/** The names of the groups. */
export const GROUPS: Record<Group, string> = {
	goTo: m.action_group_go_to(),
	games: m.action_group_games(),
	settings: m.action_group_settings(),
	moves: m.action_group_moves(),
	training: m.action_group_training(),
	board: m.action_group_board(),
	app: m.action_group_app()
};

export interface ActionInfo {
	label: string;
	/** A shorter label, for under the name of its group. */
	inGroup?: string;
	group: Group;
	/** The one it has until the player changes it. Everything else asks `shortcuts.svelte.ts`. See also `keys.ts`. */
	shortcut?: string;
	/** Holding the keys down does it again and again. */
	repeats?: true;
	/** Other words to find it by. */
	keywords?: string[];
}

export type ActionId =
	| `go-${Destination['id']}`
	| `settings-${SectionId}`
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
	| 'best-move'
	| 'back-to-game'
	| 'undo-move'
	| 'train-rated'
	| 'train-rush'
	| 'train-mistakes'
	| 'end-run'
	| 'puzzle-hint'
	| 'puzzle-retry'
	| 'puzzle-solution'
	| 'puzzle-next'
	| 'flip-board'
	| 'toggle-engine'
	| 'show-threat'
	| 'toggle-arrows'
	| 'set-up'
	| 'reset-board'
	| 'save-analysis'
	| 'copy-fen'
	| 'copy-pgn'
	| 'save-board-png'
	| 'save-board-svg'
	| 'describe-position'
	| 'show-jobs'
	| 'show-help'
	| 'show-privacy'
	| 'report-problem'
	| 'show-commands'
	| 'show-shortcuts';

/** A message with search words, which a translation may have more or fewer of. */
const words = (message: string): string[] => message.split(' ');

const goTo = Object.fromEntries(
	destinations.map(({ id, label, shortcut }) => [`go-${id}`, { label, group: 'goTo', shortcut }])
) as Record<`go-${Destination['id']}`, ActionInfo>;

const toSettings = Object.fromEntries(
	sections.map(({ id, label, keywords }): [string, ActionInfo] => [
		`settings-${id}`,
		{
			label: m.action_settings_section({ section: label }),
			inGroup: label,
			group: 'settings',
			keywords: words(keywords)
		}
	])
) as Record<`settings-${SectionId}`, ActionInfo>;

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
	...toSettings,
	'previous-move': {
		label: m.action_previous_move(),
		group: 'moves',
		shortcut: 'ArrowLeft',
		repeats: true
	},
	'next-move': {
		label: m.action_next_move(),
		group: 'moves',
		shortcut: 'ArrowRight',
		repeats: true
	},
	'first-move': {
		label: m.action_first_move(),
		group: 'moves',
		shortcut: 'Home',
		keywords: words(m.action_first_move_keywords())
	},
	'last-move': {
		label: m.action_last_move(),
		group: 'moves',
		shortcut: 'End',
		keywords: words(m.action_last_move_keywords())
	},
	'previous-line': {
		label: m.action_previous_line(),
		group: 'moves',
		shortcut: 'ArrowUp',
		keywords: words(m.action_line_keywords())
	},
	'next-line': {
		label: m.action_next_line(),
		group: 'moves',
		shortcut: 'ArrowDown',
		keywords: words(m.action_line_keywords())
	},
	'next-mistake': {
		label: m.action_next_mistake(),
		group: 'moves',
		shortcut: 'N',
		keywords: words(m.action_next_mistake_keywords())
	},
	'best-move': {
		label: m.action_best_move(),
		group: 'moves',
		shortcut: 'H',
		keywords: words(m.action_best_move_keywords())
	},
	'back-to-game': {
		label: m.action_back_to_game(),
		group: 'moves',
		shortcut: 'B',
		keywords: words(m.action_back_to_game_keywords())
	},
	'undo-move': {
		label: m.action_undo_move(),
		group: 'moves',
		shortcut: 'Mod+Z',
		repeats: true,
		keywords: words(m.action_undo_move_keywords())
	},
	'train-rated': {
		label: m.action_train_rated(),
		group: 'training',
		keywords: words(m.action_train_rated_keywords())
	},
	'train-rush': {
		label: m.action_train_rush(),
		group: 'training',
		keywords: words(m.action_train_rush_keywords())
	},
	'train-mistakes': {
		label: m.action_train_mistakes(),
		group: 'training',
		keywords: words(m.action_train_mistakes_keywords())
	},
	'end-run': {
		label: m.action_end_run(),
		group: 'training',
		keywords: words(m.action_end_run_keywords())
	},
	'puzzle-hint': {
		label: m.action_puzzle_hint(),
		group: 'training',
		shortcut: 'T',
		keywords: words(m.action_puzzle_hint_keywords())
	},
	'puzzle-retry': {
		label: m.action_puzzle_retry(),
		group: 'training',
		shortcut: 'R',
		keywords: words(m.action_puzzle_retry_keywords())
	},
	'puzzle-solution': {
		label: m.action_puzzle_solution(),
		group: 'training',
		shortcut: 'S',
		keywords: words(m.action_puzzle_solution_keywords())
	},
	'puzzle-next': {
		label: m.action_puzzle_next(),
		group: 'training',
		shortcut: 'P',
		keywords: words(m.action_puzzle_next_keywords())
	},
	'flip-board': {
		label: m.action_flip_board(),
		group: 'board',
		shortcut: 'F',
		keywords: words(m.action_flip_board_keywords())
	},
	'toggle-engine': {
		label: m.action_toggle_engine(),
		group: 'board',
		shortcut: 'E',
		keywords: words(m.action_toggle_engine_keywords())
	},
	'show-threat': {
		label: m.action_show_threat(),
		group: 'board',
		shortcut: 'X'
	},
	'toggle-arrows': {
		label: m.action_toggle_arrows(),
		group: 'board',
		shortcut: 'A',
		keywords: words(m.action_toggle_arrows_keywords())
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
		keywords: words(m.action_describe_position_keywords())
	},
	'show-jobs': {
		label: m.action_show_jobs(),
		group: 'app',
		keywords: words(m.action_show_jobs_keywords())
	},
	'show-help': {
		label: m.action_show_help(),
		group: 'app',
		shortcut: 'F1',
		keywords: words(m.action_show_help_keywords())
	},
	'show-privacy': {
		label: m.action_show_privacy(),
		group: 'app',
		keywords: words(m.action_show_privacy_keywords())
	},
	'report-problem': {
		label: m.action_report_problem(),
		group: 'app',
		keywords: words(m.action_report_problem_keywords())
	},
	'show-commands': { label: m.action_show_commands(), group: 'app', shortcut: 'Mod+K' },
	'show-shortcuts': {
		label: m.action_show_shortcuts(),
		group: 'app',
		shortcut: '?',
		keywords: words(m.action_show_shortcuts_keywords())
	}
};

export const actionIds = Object.keys(catalogue) as ActionId[];

/** The actions of each group. */
export const groups = [...new Set(actionIds.map((id) => catalogue[id].group))].map((group) => ({
	group,
	name: GROUPS[group],
	ids: actionIds.filter((id) => catalogue[id].group === group)
}));

/** The keys of the board itself. `Chessboard.svelte` handles them. */
export const boardKeys: readonly { label: string; keys: string[] }[] = [
	{ label: m.action_board_move_focus(), keys: ['←', '↑', '↓', '→'] },
	{ label: m.action_board_row_ends(), keys: [m.key_home(), m.key_end()] },
	{ label: m.action_board_pick_up(), keys: [m.key_enter(), m.key_space()] },
	{ label: m.action_board_put_back(), keys: [m.key_escape()] }
];
