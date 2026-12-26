<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { APP_NAME } from '#lib/app-name.ts';
	import { openAnalysis } from '#lib/analyze/actions.ts';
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

	function analyse() {
		const { at, orientation } = review.board;
		void openAnalysis(analyze, { kind: 'openReview', from: at }, orientation, () => goto('/analyze'));
	}
</script>

<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: m.screen_review() })}</title>
</svelte:head>

{#if review.game || review.error !== null}
	<ReviewScreen {review} onanalyse={analyse} />
{:else if review.isEmpty}
	<EmptyScreen title={m.screen_review()} text={m.screen_review_empty()}>
		{#snippet actions()}
			<Button size="lg" href="/history">{m.screen_review_choose()}</Button>
		{/snippet}
	</EmptyScreen>
{/if}
