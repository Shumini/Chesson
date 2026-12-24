/** What the player can do with a game in the list. */

import { toast } from 'svelte-sonner';
import { commands } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';
import { formatPlayers } from './format.ts';
import { gameList, type Game } from './games.svelte.ts';

/** How long a deletion can be undone (FR-APP-14). */
const UNDO_MS = 10_000;

/** Runs a change of the library and shows it in the list. Says so when it fails, and returns whether it worked. */
async function change(run: () => Promise<unknown>): Promise<boolean> {
	try {
		await run();
		return true;
	} catch (e) {
		toast.error(messageOf(e));
		return false;
	} finally {
		gameList.reload();
	}
}

/** The deletions that the message on screen can undo, the latest first. */
let deleted: Game[] = [];

/** One message for all deletions, because the page shows only the latest few messages. */
export async function deleteGame(game: Game): Promise<void> {
	if (!(await change(() => commands.deleteGame(game.id)))) return;
	deleted = [game, ...deleted];
	const games = deleted;
	const forget = () => (deleted = []);
	const more = games.length - 1;
	const last = formatPlayers(game);
	toast(m.games_deleted({ count: games.length }), {
		id: 'deleted',
		description: more === 0 ? last : m.common_count_and_more({ names: last, count: more }),
		duration: UNDO_MS,
		onAutoClose: forget,
		onDismiss: forget,
		action: {
			label: more === 0 ? m.common_undo() : m.games_undo_all(),
			onClick: () => {
				forget();
				void change(() => Promise.all(games.map(({ id }) => commands.restoreGame(id))));
			}
		}
	});
}

export async function excludeGame({ id }: Game, excluded: boolean): Promise<void> {
	await change(() => commands.excludeGame(id, excluded));
}
