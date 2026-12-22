<script lang="ts">
	import { deleteGame, excludeGame } from '#lib/library/actions.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
</script>

<svelte:head>
	<title>Review · Chesson</title>
</svelte:head>

<GamesScreen
	list={gameList}
	importState={imports.state}
	onimport={imports.begin}
	onexclude={excludeGame}
	ondelete={deleteGame}
/>
