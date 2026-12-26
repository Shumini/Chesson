<!--
	@component
	Tells the player on every screen that an update is ready, and after it what is new (UF-15). Sits once in the root
	layout.
-->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import NewsDialog from './NewsDialog.svelte';
	import { newsSince } from './news.ts';
	import { offerRestart, withdrawOffer } from './notice.ts';
	import { updates } from './updates.svelte.ts';

	onMount(() => void updates.watch());

	$effect(() => {
		const { ready } = updates;
		const isLooking = updates.state?.stage.kind === 'looking';
		untrack(() => {
			if (ready !== null) offerRestart(ready);
			// The player may turn updates off, which deletes this one. While the app looks, it is still there.
			else if (!isLooking) withdrawOffer();
		});
	});

	const news = $derived(updates.newsSince === null ? [] : newsSince(updates.newsSince));
</script>

<NewsDialog news={news.length > 0 ? news : null} onclose={updates.newsSeen} />
