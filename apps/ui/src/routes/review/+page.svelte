<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { changeAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { review } from '#lib/review/review.svelte.ts';
	import ReviewScreen from '#lib/review/ReviewScreen.svelte';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';

	onMount(() => review.leave);
	$effect(() => {
		// The message about a deleted game can bring it back while this screen is open.
		void gameList.revision;
		untrack(() => void review.resume());
	});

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

{#if review.game || review.error !== null}
	<ReviewScreen {review} onanalyse={() => void analyse()} />
{:else if review.isEmpty}
	<EmptyScreen title={m.screen_review()} text={m.screen_review_empty()}>
		{#snippet actions()}
			<Button size="lg" href="/history">{m.screen_review_choose()}</Button>
		{/snippet}
	</EmptyScreen>
{/if}
