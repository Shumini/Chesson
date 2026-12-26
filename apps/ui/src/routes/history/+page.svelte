<script lang="ts">
	import { goto } from '$app/navigation';
	import { APP_NAME } from '#lib/app-name.ts';
	import { openGame } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import { deleteGame, excludeGame } from '#lib/library/actions.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { lastReview } from '#lib/review/last.svelte.ts';
	import { manyReviews } from '#lib/review/many.svelte.ts';
	import { backToReview, openFromList } from '#lib/review/open.ts';

	$effect(() => {
		// It may have been deleted, or brought back.
		void gameList.revision;
		void lastReview.read();
	});
</script>

<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: m.screen_history() })}</title>
</svelte:head>

<GamesScreen
	list={gameList}
	importState={imports.state}
	lastReview={lastReview.game}
	onback={(game) => void backToReview(game)}
	onimport={imports.begin}
	onopen={(game) => void openFromList(game)}
	onreviewall={(selection) => void manyReviews.ask(selection, () => gameList.selection.stop())}
	onanalyse={(game) => void openGame(analyze, game, () => goto('/analyze'))}
	onexclude={excludeGame}
	ondelete={deleteGame}
/>
