<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { openAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import type { FinishedPuzzleDto as FinishedPuzzle } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { packs } from '#lib/puzzles/packs.svelte.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { mode } from '#lib/training/mode.svelte.ts';
	import NoPuzzles from '#lib/training/NoPuzzles.svelte';
	import PuzzleScreen from '#lib/training/PuzzleScreen.svelte';
	import { rush } from '#lib/training/rush.svelte.ts';
	import RushScreen from '#lib/training/RushScreen.svelte';
	import { training } from '#lib/training/training.svelte.ts';

	let now = $state(Date.now());

	onMount(() => {
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});

	const screens = { rated: training, rush };
	/** What the player trains with. */
	const chosen = $derived(screens[mode.now]);
	const hasPuzzles = $derived(mode.now === 'rated' ? training.state?.puzzle : rush.state?.hasPuzzles);

	$effect(() => {
		const { leave } = chosen;
		untrack(() => void open());
		return leave;
	});

	async function open() {
		await chosen.open();
		if (chosen.state && !hasPuzzles) await packs.load();
	}

	$effect(() => {
		// The download that was started here, or in Settings, is done.
		if (!packs.installed?.length) return;
		untrack(() => {
			if (chosen.state && !hasPuzzles) void chosen.open();
		});
	});

	/** Tries again, whatever didn't work. */
	function look() {
		jobs.error = null;
		void packs.load();
	}

	const analyse = (puzzle: FinishedPuzzle) =>
		void openAnalysis(analyze, { kind: 'openPuzzle', puzzle }, chosen.board.side, () => goto('/analyze'));
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_train() })}</title>
</svelte:head>

{#if hasPuzzles && mode.now === 'rated'}
	<PuzzleScreen {training} onanalyse={() => analyse({ kind: 'rated' })} offline={network.settings?.offline} />
{:else if hasPuzzles}
	<RushScreen
		{rush}
		onanalyse={(number) => analyse({ kind: 'rush', number })}
		offline={network.settings?.offline}
	/>
{:else if chosen.error}
	<EmptyScreen title={m.training_not_opened()} text={chosen.error}>
		{#snippet actions()}
			<Button size="lg" onclick={() => void open()}>{m.common_retry()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if chosen.state}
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
