/** What the player can do with a game in the list. */

import { toast } from 'svelte-sonner';
import { commands } from '#lib/bindings.ts';
import { gameList, type Game } from './games.svelte.ts';
import { messageOf } from './import.svelte.ts';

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

export async function deleteGame({ id, white, black }: Game): Promise<void> {
	if (!(await change(() => commands.deleteGame(id)))) return;
	toast('Game deleted', {
		description: `${white} – ${black}`,
		duration: UNDO_MS,
		action: { label: 'Undo', onClick: () => void change(() => commands.restoreGame(id)) }
	});
}

export async function excludeGame({ id }: Game, excluded: boolean): Promise<void> {
	await change(() => commands.excludeGame(id, excluded));
}
