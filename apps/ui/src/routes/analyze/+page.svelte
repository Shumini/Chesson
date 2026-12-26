<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { openGame } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import AnalyzeScreen from '#lib/analyze/AnalyzeScreen.svelte';
	import { gameList, latestGames } from '#lib/library/games.svelte.ts';
	import { imports } from '#lib/library/import.svelte.ts';
	import LatestGames from '#lib/library/LatestGames.svelte';
	import { m } from '#lib/paraglide/messages.js';

	$effect(() => {
		void gameList.revision;
		void latestGames.read();
	});
</script>

<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: m.screen_analyze() })}</title>
</svelte:head>

<AnalyzeScreen {analyze}>
	{#snippet start()}
		<LatestGames
			games={latestGames.games}
			error={latestGames.error}
			onopen={(game) => void openGame(analyze, game)}
			onimport={imports.begin}
			onretry={latestGames.read}
		/>
	{/snippet}
</AnalyzeScreen>
