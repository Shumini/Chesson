<!--
	@component
	Rated puzzles on the Train screen (UF-05), with the themes to choose from and the player's rating.
-->
<script lang="ts">
	import ArrowUpRightIcon from '@lucide/svelte/icons/arrow-up-right';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import { listed } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import RatingProgress from './RatingProgress.svelte';
	import SolverScreen from './SolverScreen.svelte';
	import { aboutPuzzle, changeText, spokenChange } from './format.ts';
	import type { InTask } from './mode.svelte.ts';
	import ThemePicker from './ThemePicker.svelte';
	import { themeName } from './themes.ts';
	import type { Training } from './training.svelte.ts';

	interface Props {
		training: Training;
		/** They belong to a task of the day, which also chooses the themes. */
		inTask?: InTask | null;
		/** Goes on with the puzzle on the Analyze screen. */
		onanalyse: () => void;
		/** The player has the app offline. */
		offline?: boolean;
	}

	let { training, inTask = null, onanalyse, offline = false }: Props = $props();

	const result = $derived(training.board.puzzle?.result ?? null);
	const change = $derived(result?.change ?? null);
	const rating = $derived(training.state?.rating ?? null);
	const chosen = $derived(training.themes);
	/** What the puzzles were chosen by. */
	const choice = $derived.by(() => {
		if (training.state?.isDaily) return m.today_daily();
		if (chosen.length === 0) return m.training_all_themes();
		return chosen.length <= 3
			? listed(chosen.map(themeName))
			: m.training_themes_chosen({ count: chosen.length });
	});

	let tab = $state('puzzle');
	$effect(() => {
		// What the player has done since changes the numbers.
		void result;
		if (tab !== 'puzzle') void training.loadProgress();
	});
</script>

<SolverScreen
	solver={training}
	now="rated"
	{inTask}
	task={m.training_find_best()}
	{onanalyse}
	bind:tab
	tabs={inTask
		? []
		: [
				{ value: 'themes', label: m.training_tab_themes() },
				{ value: 'progress', label: m.training_tab_progress() }
			]}
	counted={change !== null && rating ? spokenChange(change, rating.points) : ''}
	{choice}
>
	{#snippet aside()}
		{#if rating}
			<p class="flex items-baseline gap-2 tabular-nums">
				<span class="text-sm text-muted-foreground">{m.training_rating()}</span>
				<span
					data-slot="puzzle-rating"
					class="text-xl font-bold"
					title={rating.isProvisional ? m.training_rating_provisional_help() : undefined}
				>
					{rating.isProvisional ? m.training_rating_provisional({ rating: rating.points }) : rating.points}
				</span>
			</p>
		{/if}
	{/snippet}

	{#snippet mark()}
		{#if change !== null}
			<p class="text-base font-bold tabular-nums" data-slot="rating-change">{changeText(change)}</p>
		{/if}
	{/snippet}

	{#snippet about()}
		{#if result}<p class="text-sm text-muted-foreground">{aboutPuzzle(result)}</p>{/if}
	{/snippet}

	{#snippet others()}
		<Tabs.Content value="themes" class="flex min-h-moves flex-1 flex-col">
			<ScrollArea class="min-h-moves flex-1 contain-size">
				<div class="relative px-(--card-spacing) pb-2">
					{#if training.progress}
						<ThemePicker
							themes={training.progress.themes}
							{chosen}
							onchoose={(themes) => void training.chooseThemes(themes)}
						/>
					{/if}
				</div>
			</ScrollArea>
		</Tabs.Content>
		<Tabs.Content value="progress" class="px-(--card-spacing)">
			{#if training.progress}<RatingProgress progress={training.progress} />{/if}
		</Tabs.Content>
	{/snippet}

	{#snippet source()}
		<Button
			variant="ghost"
			title={m.training_game_help()}
			disabled={offline}
			onclick={() => void training.openGame()}
		>
			{m.training_game()}
			<ArrowUpRightIcon data-icon="inline-end" class="rtl:-scale-x-100" />
		</Button>
	{/snippet}
</SolverScreen>
