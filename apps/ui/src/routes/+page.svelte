<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
</script>

<svelte:head>
	<title>Today · Chesson</title>
</svelte:head>

<EmptyScreen
	title="Today"
	text="Your plan for the day will be here once your own games are imported and reviewed."
>
	{#snippet actions()}
		<Button href="/analyze">Open the analysis board</Button>
	{/snippet}
</EmptyScreen>
