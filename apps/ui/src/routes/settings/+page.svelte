<script lang="ts">
	import { onMount } from 'svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import MyNamesCard from '#lib/library/MyNamesCard.svelte';
	import { myNames } from '#lib/library/names.svelte.ts';

	onMount(() => void myNames.load());
</script>

<svelte:head>
	<title>Settings · Chesson</title>
</svelte:head>

<main class="size-full overflow-y-auto">
	<div class="mx-auto flex w-full max-w-xl flex-col gap-6 p-6 compact:gap-3">
		<h1 class="text-2xl font-semibold">Settings</h1>
		<DisplayCard />
		<MyNamesCard names={myNames.all} error={myNames.error} onmark={myNames.mark} />
	</div>
</main>
