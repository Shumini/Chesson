<script lang="ts">
	import { goto } from '$app/navigation';
	import { changeAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import { deleteGame, excludeGame } from '#lib/library/actions.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_review() })}</title>
</svelte:head>

<GamesScreen
	list={gameList}
	importState={imports.state}
	onimport={imports.begin}
	onanalyse={async ({ id }) => {
		if (await changeAnalysis(analyze, { kind: 'open', game: id })) await goto('/analyze');
	}}
	onexclude={excludeGame}
	ondelete={deleteGame}
/>
