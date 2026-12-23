/** The way from a list of games to one of them. */

import { goto } from '$app/navigation';
import { openGame } from '#lib/analyze/actions.ts';
import { analyze } from '#lib/analyze/analyze.svelte.ts';
import type { Game } from '#lib/library/games.svelte.ts';
import { review } from './review.svelte.ts';

/** Opens the review of a game, or an analysis that the player saved where it was made. */
export async function openFromList(game: Game): Promise<void> {
	if (game.source === 'analysis') {
		await openGame(analyze, game, () => goto('/analyze'));
		return;
	}
	void review.open(game);
	await goto('/review/game');
}
