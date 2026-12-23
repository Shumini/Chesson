/** Everything a player can do by a shortcut or from the command palette (FR-APP-04, FR-APP-05). */

import { destinations, type Destination } from '#lib/shell/navigation.ts';

export interface ActionInfo {
	label: string;
	group: 'Go to' | 'Games' | 'Board' | 'App';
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
	destinations.map(({ id, label, shortcut }) => [`go-${id}`, { label, group: 'Go to', shortcut }])
) as Record<`go-${Destination['id']}`, ActionInfo>;

/** In the order in which they are shown. */
export const catalogue: Readonly<Record<ActionId, ActionInfo>> = {
	...goTo,
	'import-games': {
		label: 'Import games',
		group: 'Games',
		shortcut: 'Mod+O',
		keywords: ['open', 'PGN', 'file', 'folder', 'paste']
	},
	'add-account': {
		label: 'Add a Chess.com or Lichess account',
		group: 'Games',
		keywords: ['link', 'username', 'online']
	},
	'sync-accounts': {
		label: 'Fetch new games from my accounts',
		group: 'Games',
		keywords: ['sync', 'update', 'refresh', 'Chess.com', 'Lichess']
	},
	'undo-move': {
		label: 'Take back the last move',
		group: 'Board',
		shortcut: 'Mod+Z',
		where: 'outsideText',
		repeats: true,
		keywords: ['undo']
	},
	'flip-board': {
		label: 'Flip the board',
		group: 'Board',
		shortcut: 'F',
		where: 'board',
		keywords: ['turn', 'side']
	},
	'reset-board': { label: 'Reset the board', group: 'Board', keywords: ['start', 'new', 'clear'] },
	'copy-fen': {
		label: 'Copy the position as FEN',
		group: 'Board',
		shortcut: 'Mod+Shift+C'
	},
	'show-jobs': {
		label: 'Show background jobs',
		group: 'App',
		keywords: ['progress', 'pause', 'cancel', 'imports', 'syncs']
	},
	'show-commands': { label: 'Commands', group: 'App', shortcut: 'Mod+K' },
	'show-shortcuts': {
		label: 'Keyboard shortcuts',
		group: 'App',
		shortcut: '?',
		where: 'outsideText',
		keywords: ['keys', 'help']
	}
};

export const actionIds = Object.keys(catalogue) as ActionId[];

/** The keys of the board itself. `Chessboard.svelte` handles them. */
export const boardKeys: readonly { label: string; keys: string[] }[] = [
	{ label: 'Move between squares', keys: ['←', '↑', '↓', '→'] },
	{ label: 'Go to the end of the row', keys: ['Home', 'End'] },
	{ label: 'Pick up a piece, or put it down', keys: ['Enter', 'Space'] },
	{ label: 'Put the piece back', keys: ['Esc'] }
];
