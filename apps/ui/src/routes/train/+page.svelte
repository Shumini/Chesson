<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { openAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { packs } from '#lib/puzzles/packs.svelte.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import NoPuzzles from '#lib/training/NoPuzzles.svelte';
	import PuzzleScreen from '#lib/training/PuzzleScreen.svelte';
	import { training } from '#lib/training/training.svelte.ts';

	let now = $state(Date.now());

	onMount(() => {
		void open();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => {
			clearInterval(clock);
			training.leave();
		};
	});

	async function open() {
		await training.open();
		if (training.state && !training.puzzle) await packs.load();
	}

	$effect(() => {
		// The download that was started here, or in Settings, is done.
		if (!packs.installed?.length) return;
		untrack(() => {
			if (training.state && !training.puzzle) void training.open();
		});
	});

	/** Tries again, whatever didn't work. */
	function look() {
		jobs.error = null;
		void packs.load();
	}

	const analyse = () =>
		void openAnalysis(analyze, { kind: 'openPuzzle' }, training.side, () => goto('/analyze'));
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_train() })}</title>
</svelte:head>

{#if training.puzzle}
	<PuzzleScreen {training} onanalyse={analyse} offline={network.settings?.offline} />
{:else if training.error}
	<EmptyScreen title={m.training_not_opened()} text={training.error}>
		{#snippet actions()}
			<Button size="lg" onclick={() => void open()}>{m.common_retry()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if training.state}
	<NoPuzzles
		offers={packs.offers}
		jobs={jobs.all}
		error={packs.error ?? jobs.error ?? packs.lookError}
		{now}
		offline={network.settings?.offline}
		ondownload={(pack) => void packs.download(pack)}
		onlook={look}
		onjob={(job, change) => void jobs.change(job, change)}
	/>
{:else}
	<EmptyScreen title={m.screen_train()} text={m.training_loading()} />
{/if}
