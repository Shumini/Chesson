<script lang="ts">
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_train() })}</title>
</svelte:head>

<EmptyScreen title={m.screen_train()} text={m.screen_train_empty()} pieces />
