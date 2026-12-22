<!--
	@component
	The games in the library, with filters above them, and what to do when there are none (FR-DB-01, FR-APP-06).
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { ImportStateDto_Serialize as ImportState, SpeedDto as Speed } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { RESULTS, SPEEDS } from './format.ts';
	import type { Game, GameList } from './games.svelte.ts';
	import GamesTable from './GamesTable.svelte';
	import { games } from './report.ts';

	interface Props {
		list: GameList;
		importState: ImportState;
		/** Opens the import window. */
		onimport: () => void;
		/** Leaves a game out of statistics, or counts it again. */
		onexclude: (game: Game, excluded: boolean) => void;
		ondelete: (game: Game) => void;
	}

	let { list, importState, onimport, onexclude, ondelete }: Props = $props();

	$effect(() => list.show(0, 0));

	const progress = $derived.by(() => {
		if (importState.kind !== 'importing') return null;
		const { offer, totals } = importState;
		return Math.floor((100 * totals.read) / Math.max(offer.games, 1));
	});
</script>

{#snippet importButton()}
	{#if progress === null}
		<Button size="lg" onclick={onimport}>Import games</Button>
	{:else}
		<Button size="lg" variant="outline" class="tabular-nums" onclick={onimport}>
			Importing, {progress}%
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
					<span class="sr-only">{name}:</span>
					{value === null ? all : options[value]}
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
					<DropdownMenu.RadioItem value={option}>{label}</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{/snippet}

{#if list.error !== null}
	<EmptyScreen title="Your games could not be read" text={list.error}>
		{#snippet actions()}
			<Button size="lg" onclick={() => list.reload()}>Try again</Button>
		{/snippet}
	</EmptyScreen>
{:else if list.empty}
	<EmptyScreen
		title="Review"
		text="Your games will be here. Import them from a PGN file, which every chess program and site can export."
		actions={importButton}
	/>
{:else}
	<!-- With large text in a small window the filters take most of it, so the screen scrolls as well. -->
	<main class="flex size-full flex-col gap-4 overflow-y-auto pt-6 compact:gap-3">
		<header class="flex flex-wrap items-center gap-2 px-4">
			<div class="mr-auto">
				<h1 class="text-2xl font-semibold">Review</h1>
				<p class="text-sm text-muted-foreground tabular-nums" role="status">
					{list.total === null ? 'Loading your games' : games(list.total)}
				</p>
			</div>
			<Input
				type="search"
				class="h-10 max-w-xs min-w-32 flex-1"
				placeholder="Player"
				aria-label="Player"
				bind:value={() => list.filters.player, (player: string) => list.change({ player })}
			/>
			{@render filter('Time control', 'All speeds', SPEEDS, list.filters.speed, (speed) =>
				list.change({ speed: speed as Speed | null })
			)}
			{@render filter('Result', 'All results', RESULTS, list.filters.result, (result) =>
				list.change({ result })
			)}
			{@render importButton()}
		</header>
		{#if list.total === null}
			<div class="grid gap-4 px-4" aria-hidden="true">
				{#each { length: 8 }, i (i)}
					<Skeleton class="h-6 w-full" />
				{/each}
			</div>
		{:else if list.total === 0}
			<div class="flex flex-1 flex-col items-center justify-center gap-4 text-center">
				<p class="text-muted-foreground">No games match these filters.</p>
				<Button variant="outline" onclick={() => list.clearFilters()}>Clear filters</Button>
			</div>
		{:else}
			<GamesTable {list} {onexclude} {ondelete} />
		{/if}
	</main>
{/if}
