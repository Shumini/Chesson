<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { gameList, latestGames } from '#lib/library/games.svelte.ts';
	import { imports } from '#lib/library/import.svelte.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const { games, error } = $derived(latestGames);

	$effect(() => {
		void gameList.revision;
		void latestGames.read();
	});
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_today() })}</title>
</svelte:head>

{#if error !== null}
	<EmptyScreen title={m.games_unreadable()} text={error}>
		{#snippet actions()}
			<Button size="lg" onclick={latestGames.read}>{m.games_try_again()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if games}
	{@const hasGames = games.length > 0}
	<EmptyScreen
		title={m.screen_today()}
		text={hasGames ? m.screen_today_games() : m.screen_today_empty()}
		pieces
	>
		{#snippet actions()}
			<div class="flex flex-wrap justify-center gap-2">
				{#if hasGames}
					<Button size="lg" href="/history">{m.screen_today_see_games()}</Button>
				{:else}
					<Button size="lg" onclick={imports.begin}>{m.games_import()}</Button>
				{/if}
				<Button size="lg" variant="outline" href="/analyze">{m.screen_today_open_board()}</Button>
			</div>
		{/snippet}
	</EmptyScreen>
{/if}
