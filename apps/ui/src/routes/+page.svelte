<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_today() })}</title>
</svelte:head>

<EmptyScreen title={m.screen_today()} text={m.screen_today_empty()}>
	{#snippet actions()}
		<Button href="/analyze">{m.screen_today_open_board()}</Button>
	{/snippet}
</EmptyScreen>
