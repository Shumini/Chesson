<!--
	@component
	The games in the library, with filters above them, and what to do when there are none (FR-DB-01, FR-APP-06).
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import SearchIcon from '@lucide/svelte/icons/search';
	import type { ImportStateDto_Serialize as ImportState, SpeedDto as Speed } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import * as InputGroup from '#lib/components/ui/input-group/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { RESULTS, SPEEDS } from './format.ts';
	import type { Game, GameList } from './games.svelte.ts';
	import GamesTable from './GamesTable.svelte';
	import { games } from './report.ts';
	import SpeedIcon from './SpeedIcon.svelte';

	interface Props {
		list: GameList;
		importState: ImportState;
		/** Opens the import window. */
		onimport: () => void;
		/** Opens a game on the Analyze screen. */
		onanalyse: (game: Game) => void;
		/** Leaves a game out of statistics, or counts it again. */
		onexclude: (game: Game, excluded: boolean) => void;
		ondelete: (game: Game) => void;
	}

	let { list, importState, onimport, onanalyse, onexclude, ondelete }: Props = $props();

	$effect(() => list.show(0, 0));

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

{#snippet filter(
	name: string,
	all: string,
	options: Record<string, string>,
	value: string | null,
	change: (value: string | null) => void
)}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button size="lg" variant="outline" {...props}>
					<span class="sr-only">{m.common_name_of_setting({ name })}</span>
					<!-- Results such as `1–0` read from left to right in every language. -->
					<span dir="auto">{value === null ? all : options[value]}</span>
					<ChevronDownIcon data-icon="inline-end" />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end">
			<DropdownMenu.RadioGroup
				bind:value={() => value ?? '', (chosen) => change(chosen === '' ? null : chosen)}
			>
				<DropdownMenu.RadioItem value="">{all}</DropdownMenu.RadioItem>
				{#each Object.entries(options) as [option, label] (option)}
					<DropdownMenu.RadioItem value={option}>
						{#if option in SPEEDS}<SpeedIcon speed={option as Speed} />{/if}
						<span dir="auto">{label}</span>
					</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{/snippet}

{#if list.error !== null}
	<EmptyScreen title={m.games_unreadable()} text={list.error}>
		{#snippet actions()}
			<Button size="lg" onclick={() => list.reload()}>{m.games_try_again()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if list.empty}
	<EmptyScreen title={m.screen_review()} text={m.screen_review_empty()} actions={importButton} />
{:else}
	<!-- With large text in a small window the filters take most of it, so the screen scrolls as well. -->
	<main class="@container flex size-full flex-col gap-4 overflow-y-auto pt-6 compact:gap-3">
		<header class="flex flex-wrap items-center gap-2 px-4 @xl:px-6">
			<div class="me-auto">
				<h1 class="text-2xl font-semibold">{m.screen_review()}</h1>
				<p class="text-sm text-muted-foreground tabular-nums" role="status">
					{list.total === null ? m.games_loading() : games(list.total)}
				</p>
			</div>
			<InputGroup.Root class="h-10 max-w-xs min-w-32 flex-1">
				<InputGroup.Input
					type="search"
					placeholder={m.games_player()}
					aria-label={m.games_player()}
					bind:value={() => list.filters.player, (player: string) => list.change({ player })}
				/>
				<InputGroup.Addon><SearchIcon aria-hidden="true" /></InputGroup.Addon>
			</InputGroup.Root>
			{@render filter(m.games_speed(), m.games_all_speeds(), SPEEDS, list.filters.speed, (speed) =>
				list.change({ speed: speed as Speed | null })
			)}
			{@render filter(m.games_result(), m.games_all_results(), RESULTS, list.filters.result, (result) =>
				list.change({ result })
			)}
			{@render importButton()}
		</header>
		{#if list.total === null}
			<div class="grid gap-4 px-4 @xl:px-6" aria-hidden="true">
				{#each { length: 8 }, i (i)}
					<Skeleton class="h-6 w-full" />
				{/each}
			</div>
		{:else if list.total === 0}
			<div class="flex flex-1 flex-col items-center justify-center gap-4 text-center">
				<p class="text-muted-foreground">{m.games_none_match()}</p>
				<Button variant="outline" onclick={() => list.clearFilters()}>{m.games_clear_filters()}</Button>
			</div>
		{:else}
			<!-- A card with the page's margins around it. On phones the list goes from edge to edge.
			     It cuts off the focus ring of the list, so it shows the ring itself. -->
			<div
				class="flex min-h-list flex-1 flex-col overflow-hidden bg-card has-[[data-slot=scroll-area-viewport]:focus-visible]:ring-3 has-[[data-slot=scroll-area-viewport]:focus-visible]:ring-ring @xl:mx-6 @xl:mb-6 @xl:rounded-lg @xl:shadow-2"
			>
				<GamesTable {list} {onanalyse} {onexclude} {ondelete} />
			</div>
		{/if}
	</main>
{/if}
