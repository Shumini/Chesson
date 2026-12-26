<!--
	@component
	The games in the library, with filters above them, and what to do when there are none (FR-DB-01, FR-APP-06).
-->
<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import SearchIcon from '@lucide/svelte/icons/search';
	import { tick } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { ImportStateDto_Serialize as ImportState } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import * as InputGroup from '#lib/components/ui/input-group/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { SORTS, formatOrder } from './format.ts';
	import type { Game, GameList, GameSort } from './games.svelte.ts';
	import GameCards from './GameCards.svelte';
	import LastReview from './LastReview.svelte';
	import OutcomeFilter from './OutcomeFilter.svelte';
	import { games } from './report.ts';
	import type { Selection } from './selection.svelte.ts';
	import TimeFilter from './TimeFilter.svelte';

	interface Props {
		list: GameList;
		importState: ImportState;
		/** The game that was reviewed last. The way back to it is above the list. */
		lastReview?: Game | null;
		onback?: (game: Game) => void;
		/** Opens the import window. */
		onimport: () => void;
		/** Opens the review of a game, or a saved analysis. */
		onopen: (game: Game) => void;
		/** Has many games reviewed. */
		onreviewall: (selection: Selection) => void;
		/** Opens a game on the Analyze screen. */
		onanalyse: (game: Game) => void;
		/** Leaves a game out of statistics, or counts it again. */
		onexclude: (game: Game, excluded: boolean) => void;
		ondelete: (game: Game) => void;
	}

	let {
		list,
		importState,
		lastReview = null,
		onback,
		onimport,
		onopen,
		onreviewall,
		onanalyse,
		onexclude,
		ondelete
	}: Props = $props();

	$effect(() => list.show(0, 0));

	let heading = $state<HTMLElement>();

	function clearFilters() {
		list.clearFilters();
		// The button goes away, so the focus needs another place.
		heading?.focus();
	}

	const { selection } = $derived(list);
	const chosen = $derived(selection.count(list.total ?? 0));

	const isAll = $derived(chosen > 0 && chosen === list.total);
	let selectAll = $state<HTMLElement | null>(null);

	async function startSelection() {
		selection.start();
		await tick();
		// The button for it goes away, so the focus needs another place.
		selectAll?.focus();
	}

	function endSelection() {
		selection.stop();
		// The buttons for it go away too.
		heading?.focus();
	}

	/** Escape ends the selection, except where it clears the name that is searched for. */
	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Escape' || event.defaultPrevented || !selection.active) return;
		if (event.target instanceof HTMLInputElement && event.target.value !== '') return;
		endSelection();
	}

	const progress = $derived.by(() => {
		if (importState.kind !== 'importing') return null;
		const { offer, totals } = importState;
		return Math.floor((100 * totals.read) / Math.max(offer.games, 1));
	});
</script>

{#snippet importButton()}
	{#if progress === null}
		<Button size="lg" onclick={onimport}>{m.games_import()}</Button>
	{:else}
		<Button size="lg" variant="outline" class="tabular-nums" onclick={onimport}>
			{m.games_importing({ percent: progress })}
		</Button>
	{/if}
{/snippet}

{#snippet order()}
	{@const { sort, ascending } = list.filters}
	{@const Arrow = ascending ? ArrowUpIcon : ArrowDownIcon}
	{@const now = formatOrder(sort, ascending, list.counts?.anyMine !== false)}
	<div class="flex items-center gap-1 pointer-coarse:gap-2">
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button size="lg" variant="outline" {...props}>
						<span class="sr-only">{m.common_name_of_setting({ name: m.games_sort() })}</span>
						{SORTS[sort]}
						<ChevronDownIcon data-icon="inline-end" />
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content align="end" class="w-auto">
				<DropdownMenu.RadioGroup
					aria-label={m.games_sort()}
					bind:value={() => sort, (chosen) => list.sortBy(chosen as GameSort)}
				>
					{#each Object.entries(SORTS) as [option, label] (option)}
						<DropdownMenu.RadioItem value={option} closeOnSelect>{label}</DropdownMenu.RadioItem>
					{/each}
				</DropdownMenu.RadioGroup>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
		<Button
			size="icon-lg"
			variant="outline"
			title={now}
			aria-label={m.games_turn_round({ order: now })}
			onclick={() => list.change({ ascending: !ascending })}
		>
			<Arrow />
		</Button>
	</div>
{/snippet}

{#if list.error !== null}
	<EmptyScreen title={m.games_unreadable()} text={list.error}>
		{#snippet actions()}
			<Button size="lg" onclick={() => list.reload()}>{m.games_try_again()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if list.empty}
	<EmptyScreen title={m.screen_history()} text={m.screen_history_empty()} actions={importButton} />
{:else}
	<!-- With large text in a small window the filters take most of it, so the screen scrolls as well. -->
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<main {onkeydown} class="@container flex size-full flex-col gap-4 overflow-y-auto pt-6 compact:gap-3">
		<!-- The heading, and beside it or under it one row with everything that changes the list. -->
		<header class="flex flex-wrap items-center gap-2 px-4 @xl:px-6">
			<div class="w-full @6xl:w-auto @6xl:flex-1">
				<h1 class="text-2xl font-bold outline-none" tabindex="-1" bind:this={heading}>
					{m.screen_history()}
				</h1>
				<!-- As tall without the button, so that nothing moves when a filter is chosen. -->
				<div class="flex min-h-7 flex-wrap items-center gap-x-3 pointer-coarse:min-h-12">
					<!-- Both numbers are of the last answer, so they fit together while the next one is read. -->
					<p class="text-sm text-muted-foreground tabular-nums" role="status">
						{#if list.total === null || list.counts === null}
							{m.games_loading()}
						{:else if list.total < list.counts.library}
							{m.games_of_library({ count: list.total, library: list.counts.library })}
						{:else}
							{games(list.total)}
						{/if}
					</p>
					{#if list.filtered && list.total !== 0}
						<Button variant="link" class="min-h-7 px-0" onclick={clearFilters}>
							{m.games_clear_filters()}
						</Button>
					{/if}
				</div>
			</div>
			{#if list.counts?.anyMine === false}
				<!-- Nobody won or lost for the player until Chesson knows which player they are. -->
				<p class="w-full text-sm @6xl:w-auto">
					{m.games_nobody_is_you()}
					<Button variant="link" class="min-h-7 px-0" href="/settings/profile">
						{m.games_say_who_you_are({ app: APP_NAME })}
					</Button>
				</p>
			{:else}
				<OutcomeFilter
					value={list.filters.outcome}
					counts={list.counts?.outcomes ?? null}
					onchange={(outcome) => list.change({ outcome })}
				/>
			{/if}
			<TimeFilter
				speed={list.filters.speed}
				pace={list.filters.pace}
				counts={list.counts?.times ?? null}
				onchange={(speed, pace) => list.change({ speed, pace })}
			/>
			<InputGroup.Root class="h-10 w-search flex-auto @6xl:flex-none">
				<InputGroup.Input
					type="search"
					placeholder={m.games_player()}
					aria-label={m.games_player()}
					bind:value={() => list.filters.player, (player: string) => list.change({ player })}
				/>
				<InputGroup.Addon><SearchIcon aria-hidden="true" /></InputGroup.Addon>
			</InputGroup.Root>
			{@render order()}
			{#if !selection.active}
				<Button size="lg" variant="outline" disabled={!list.total} onclick={startSelection}>
					{m.games_select()}
				</Button>
				{@render importButton()}
			{/if}
		</header>
		{#if selection.active}
			<div
				role="group"
				aria-label={m.games_select_about()}
				class="mx-4 flex flex-wrap items-center justify-end gap-2 rounded-lg border bg-card p-2 ps-4 text-card-foreground @xl:mx-6"
			>
				<p class="me-auto font-medium tabular-nums" role="status">{m.games_selected({ count: chosen })}</p>
				<!-- One button, so that it keeps the focus. -->
				<Button
					size="lg"
					variant="ghost"
					disabled={!list.total}
					bind:ref={selectAll}
					onclick={() => (isAll ? selection.clear() : selection.selectAll())}
				>
					{isAll ? m.games_select_none() : m.games_select_all({ count: list.total ?? 0 })}
				</Button>
				<Button size="lg" variant="outline" onclick={endSelection}>{m.common_cancel()}</Button>
				<Button size="lg" disabled={chosen === 0} onclick={() => onreviewall(selection.of(list.filters))}>
					{m.review_many()}
				</Button>
			</div>
		{/if}
		{#if lastReview && !selection.active}
			<div class="px-4 @xl:px-6"><LastReview game={lastReview} onback={() => onback?.(lastReview)} /></div>
		{/if}
		{#if list.total === null}
			<div class="grid gap-4 px-4 @xl:px-6" aria-hidden="true">
				{#each { length: 8 }, i (i)}
					<Skeleton class="h-16 w-full rounded-lg" />
				{/each}
			</div>
		{:else if list.total === 0}
			<div class="flex flex-1 flex-col items-center justify-center gap-4 text-center">
				<p class="text-muted-foreground">{m.games_none_match()}</p>
				<Button variant="outline" onclick={clearFilters}>{m.games_clear_filters()}</Button>
			</div>
		{:else}
			<GameCards {list} {onopen} {onanalyse} {onexclude} {ondelete} />
		{/if}
	</main>
{/if}
