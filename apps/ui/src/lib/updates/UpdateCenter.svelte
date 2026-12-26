<!--
	@component
	Tells the player on every screen that an update is ready, and after it what is new (UF-15). Sits once in the root
	layout.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import NewsDialog from './NewsDialog.svelte';
	import { newsSince } from './news.ts';
	import { offerRestart, withdrawOffer } from './notice.ts';
	import { updates } from './updates.svelte.ts';

	onMount(() => void updates.watch());

	/** Once for each version, whatever else changes. */
	$effect(() => {
		if (updates.ready === null) return;
		offerRestart(updates.ready);
		// The player may turn updates off, which deletes this one.
		return withdrawOffer;
	});

	const since = $derived(updates.state?.newsSince ?? null);
	const news = $derived(since === null ? [] : newsSince(since));
</script>

<NewsDialog news={news.length > 0 ? news : null} onclose={updates.newsSeen} />
