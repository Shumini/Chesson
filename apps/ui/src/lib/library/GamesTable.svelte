<!--
	@component
	The games of a list, sorted by its column headers (FR-DB-01). Only the rows in view are in the page, so 50,000
	games scroll like fifty. Narrow windows leave out the last columns.
-->
<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { RESULTS, SPEEDS, formatDate, formatSource, formatTimeControl } from './format.ts';
	import type { Game, GameList, GameSort } from './games.svelte.ts';

	let { list }: { list: GameList } = $props();

	/** Rows drawn above and below the ones in view, so that scrolling shows no gap. */
	const MARGIN = 10;

	const COLUMNS: { name: string; sort?: GameSort; wide?: boolean }[] = [
		{ name: 'Date', sort: 'date' },
		{ name: 'White', sort: 'white' },
		{ name: 'Black', sort: 'black' },
		{ name: 'Result', sort: 'result' },
		{ name: 'Time', sort: 'speed', wide: true },
		{ name: 'Moves', wide: true },
		{ name: 'Source', wide: true }
	];

	let viewport = $state<HTMLElement | null>(null);
	let scrollTop = $state(0);
	let height = $state(0);
	/** The header is as high as a row. Its height follows the text size. */
	let rowHeight = $state(0);

	const total = $derived(list.total ?? 0);
	const first = $derived(rowHeight > 0 ? Math.max(0, Math.floor(scrollTop / rowHeight) - MARGIN) : 0);
	const last = $derived(
		rowHeight > 0 ? Math.min(total, Math.ceil((scrollTop + height) / rowHeight) + MARGIN) : 0
	);
	const rows = $derived(Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i));

	$effect(() => {
		const element = viewport;
		if (!element) return;
		const onScroll = () => (scrollTop = element.scrollTop);
		const resize = new ResizeObserver(() => (height = element.clientHeight));
		element.addEventListener('scroll', onScroll, { passive: true });
		resize.observe(element);
		return () => {
			element.removeEventListener('scroll', onScroll);
			resize.disconnect();
		};
	});

	$effect(() => list.show(first, Math.max(first, last - 1)));

	$effect(() => {
		// Other filters or another order start at the top.
		void list.filters;
		if (viewport) viewport.scrollTop = 0;
	});
</script>

{#snippet player(name: string, elo: number | null, won: boolean)}
	<span class={['truncate', won && 'font-semibold']} title={name}>{name === '?' ? 'Unknown' : name}</span>
	{#if elo !== null}
		<span class="hidden shrink-0 text-muted-foreground tabular-nums @2xl:inline">{elo}</span>
	{/if}
{/snippet}

{#snippet cells(game: Game)}
	<span role="cell" class="truncate text-muted-foreground tabular-nums">
		{game.playedOn ? formatDate(game.playedOn) : ''}
	</span>
	<span role="cell" class="flex min-w-0 items-baseline gap-2">
		{@render player(game.white, game.whiteElo, game.result === '1-0')}
	</span>
	<span role="cell" class="flex min-w-0 items-baseline gap-2">
		{@render player(game.black, game.blackElo, game.result === '0-1')}
	</span>
	<span role="cell" class="tabular-nums">
		{#if RESULTS[game.result]}
			{RESULTS[game.result]}
		{:else}
			<span class="sr-only">No result</span>
		{/if}
	</span>
	<span role="cell" class="hidden gap-2 truncate @2xl:flex">
		{game.speed ? SPEEDS[game.speed] : ''}
		<span class="text-muted-foreground tabular-nums">
			{game.timeControl ? formatTimeControl(game.timeControl) : ''}
		</span>
	</span>
	<span role="cell" class="hidden text-right tabular-nums @2xl:block">{game.moves}</span>
	<span role="cell" class="hidden truncate text-muted-foreground @2xl:block">
		{formatSource(game.source)}
	</span>
{/snippet}

<ScrollArea bind:viewportRef={viewport} viewportLabel="Games list" class="@container min-h-0 flex-1 text-sm">
	<div role="table" aria-label="Games" aria-rowcount={total + 1} aria-colcount={COLUMNS.length}>
		<div role="rowgroup" class="sticky top-0 z-10 bg-background">
			<div
				role="row"
				aria-rowindex={1}
				bind:offsetHeight={rowHeight}
				class="grid h-10 grid-cols-games-narrow items-center gap-4 border-b px-4 @2xl:grid-cols-games"
			>
				{#each COLUMNS as { name, sort, wide } (name)}
					{@const sorted = sort !== undefined && sort === list.filters.sort}
					<div
						role="columnheader"
						aria-sort={sorted ? (list.filters.ascending ? 'ascending' : 'descending') : undefined}
						class={['min-w-0', wide && 'hidden @2xl:block', name === 'Moves' && 'text-right']}
					>
						{#if sort}
							<button
								type="button"
								class="flex h-7 max-w-full items-center gap-1 rounded-sm font-medium outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring"
								onclick={() => list.sortBy(sort)}
							>
								{name}
								{#if sorted}
									{@const Icon = list.filters.ascending ? ArrowUpIcon : ArrowDownIcon}
									<Icon class="size-3 shrink-0" aria-hidden="true" />
								{/if}
							</button>
						{:else}
							<span class="font-medium">{name}</span>
						{/if}
					</div>
				{/each}
			</div>
		</div>
		<div role="rowgroup" class="relative" style:height="{total * rowHeight}px">
			<div role="presentation" class="absolute inset-x-0 top-0" style:translate="0 {first * rowHeight}px">
				{#each rows as index (index)}
					{@const game = list.row(index)}
					<div
						role="row"
						aria-rowindex={index + 2}
						class="grid h-10 grid-cols-games-narrow items-center gap-4 border-b px-4 @2xl:grid-cols-games"
					>
						{#if game}
							{@render cells(game)}
						{:else}
							<span role="cell" aria-colspan={COLUMNS.length} class="col-span-full h-2 rounded-sm bg-muted">
								<span class="sr-only">Loading</span>
							</span>
						{/if}
					</div>
				{/each}
			</div>
		</div>
	</div>
</ScrollArea>
