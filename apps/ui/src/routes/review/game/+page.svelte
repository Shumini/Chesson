<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { changeAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { review } from '#lib/review/review.svelte.ts';
	import ReviewScreen from '#lib/review/ReviewScreen.svelte';

	// No game is open after the app was started again, or the page loaded again.
	onMount(() => (review.game ? undefined : void goto('/review', { replaceState: true })));

	async function analyse() {
		const { at, orientation } = review.board;
		if (!(await changeAnalysis(analyze, { kind: 'openReview', from: at }))) return;
		analyze.orientation = orientation;
		await goto('/analyze');
	}
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_review() })}</title>
</svelte:head>

{#if review.game}
	<ReviewScreen {review} onanalyse={() => void analyse()} />
{/if}
