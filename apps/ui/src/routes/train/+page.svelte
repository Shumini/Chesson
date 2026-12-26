<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { APP_NAME } from '#lib/app-name.ts';
	import { openAnalysis } from '#lib/analyze/actions.ts';
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import type { FinishedPuzzleDto as FinishedPuzzle } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { packs } from '#lib/puzzles/packs.svelte.ts';
	import { openAt } from '#lib/review/open.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { mode, MODES } from '#lib/training/mode.svelte.ts';
	import ModeHeading from '#lib/training/ModeHeading.svelte';
	import MistakeScreen from '#lib/training/MistakeScreen.svelte';
	import { mistakes } from '#lib/training/mistakes.svelte.ts';
	import NoMistakes from '#lib/training/NoMistakes.svelte';
	import NoPuzzles from '#lib/training/NoPuzzles.svelte';
	import PuzzleScreen from '#lib/training/PuzzleScreen.svelte';
	import { rush } from '#lib/training/rush.svelte.ts';
	import RushScreen from '#lib/training/RushScreen.svelte';
	import { finish, taskAt } from '#lib/today/open.ts';
	import { today } from '#lib/today/today.svelte.ts';
	import { training } from '#lib/training/training.svelte.ts';

	let now = $state(Date.now());

	onMount(() => {
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});

	const screens = { rated: training, rush, mistakes };
	/** What the player trains with. */
	const chosen = $derived(screens[mode.now]);
	const hasPuzzles = $derived(mode.now === 'rush' ? rush.state?.hasPuzzles : chosen.board.puzzle !== null);
	/** Only the player's own mistakes need no pack. */
	const needsPack = $derived(mode.now !== 'mistakes');

	$effect(() => {
		const { leave } = chosen;
		untrack(() => void open());
		return leave;
	});

	async function open() {
		await chosen.open();
		if (needsPack && chosen.state && !hasPuzzles) await packs.load();
	}

	$effect(() => {
		// The download that was started here, or in Settings, is done.
		if (!packs.installed?.length) return;
		untrack(() => {
			if (needsPack && chosen.state && !hasPuzzles) void chosen.open();
		});
	});

	$effect(() => {
		// A review that ended in the meantime may have found the first mistake.
		if (gameList.revision === 0) return;
		untrack(() => {
			if (!needsPack && chosen.state && !hasPuzzles) void chosen.open();
		});
	});

	/** Tries again, whatever didn't work. */
	function look() {
		jobs.error = null;
		void packs.retry();
	}

	/** The task of the day that the player is at. */
	const task = $derived(taskAt('/train'));
	const inTask = $derived(task && { isFinished: task.isFinished, onfinish: () => void finish() });
	/** Changes with every puzzle and run that ends. */
	const ended = $derived(mode.now === 'rush' ? rush.run?.end : chosen.board.puzzle?.result);
	$effect(() => {
		// It may count for the task.
		if (ended && untrack(() => task)) void today.read();
	});

	const analyse = (puzzle: FinishedPuzzle) =>
		void openAnalysis(analyze, { kind: 'openPuzzle', puzzle }, chosen.board.side, () => goto('/analyze'));
</script>

<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: m.screen_train() })}</title>
</svelte:head>

{#if hasPuzzles && mode.now === 'rated'}
	<PuzzleScreen
		{training}
		{inTask}
		onanalyse={() => analyse({ kind: 'rated' })}
		offline={network.settings?.offline}
	/>
{:else if hasPuzzles && mode.now === 'mistakes'}
	<MistakeScreen
		{mistakes}
		{inTask}
		onanalyse={() => analyse({ kind: 'mistake' })}
		onreview={(game, ply) => void openAt(game, ply)}
	/>
{:else if hasPuzzles}
	<RushScreen
		{rush}
		inTask={inTask && task?.kind.kind === 'rush' ? { ...inTask, kind: task.kind.run } : null}
		onanalyse={(number) => analyse({ kind: 'rush', number })}
		offline={network.settings?.offline}
	/>
{:else if chosen.error}
	<EmptyScreen title={MODES[mode.now]} text={m.training_not_opened()}>
		<!-- The other modes may work. -->
		{#snippet heading()}<ModeHeading now={mode.now} />{/snippet}
		{#snippet actions()}
			<p class="text-destructive" role="alert">{chosen.error}</p>
			<Button size="lg" onclick={() => void open()}>{m.common_retry()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if mode.now === 'mistakes' && mistakes.state}
	<NoMistakes counts={mistakes.state} />
{:else if chosen.state}
	<NoPuzzles
		now={mode.now}
		offers={packs.offers}
		jobs={jobs.all}
		error={packs.error ?? jobs.error ?? packs.lookError}
		time={now}
		offline={network.settings?.offline}
		ondownload={(pack) => void packs.download(pack)}
		onlook={look}
		onjob={(job, change) => void jobs.change(job, change)}
	/>
{:else}
	<EmptyScreen title={m.screen_train()} text={m.training_loading()} />
{/if}
