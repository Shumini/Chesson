<!--
	@component
	The games of a list, sorted by its column headers (FR-DB-01). Only the rows in view are in the page, so 50,000
	games scroll like fifty. Narrow windows leave out the last columns.
-->
<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import EyeOffIcon from '@lucide/svelte/icons/eye-off';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { RESULTS, SPEEDS, formatDate, formatSource, formatTimeControl } from './format.ts';
	import type { Game, GameList, GameSort } from './games.svelte.ts';
	import { tick } from 'svelte';

	interface Props {
		list: GameList;
		/** Opens the game on the Analyze screen. */
		onanalyse: (game: Game) => void;
		/** Leaves the game out of statistics, or counts it again. */
		onexclude: (game: Game, excluded: boolean) => void;
		ondelete: (game: Game) => void;
	}

	let { list, onanalyse, onexclude, ondelete }: Props = $props();

	/** Rows drawn above and below the ones in view, so that scrolling shows no gap. */
	const MARGIN = 10;

	const COLUMNS: { name: string; sort?: GameSort; wide?: boolean; class?: string }[] = [
		{ name: m.games_date(), sort: 'date' },
		{ name: m.games_white(), sort: 'white' },
		{ name: m.games_black(), sort: 'black' },
		{ name: m.games_result(), sort: 'result' },
		{ name: m.games_time(), sort: 'speed', wide: true },
		{ name: m.games_moves(), wide: true, class: 'text-end' },
		{ name: m.games_source(), wide: true },
		{ name: m.games_actions(), class: 'sr-only' }
	];

	let viewport = $state<HTMLElement | null>(null);
	let scrollTop = $state(0);
	let height = $state(0);
	/** The header is as high as a row. Its height follows the text size. */
	let rowHeight = $state(0);

	/** One menu serves every row, so that a row costs no more than its text and a button. */
	let menuOpen = $state(false);
	let menu = $state.raw<{ game: Game; index: number; button: HTMLElement } | null>(null);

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

	/** Moves the keyboard to the button of this row, or of the last row if there are fewer now. */
	function focusRow(index: number) {
		viewport
			?.querySelector<HTMLElement>(`[aria-rowindex="${Math.min(index, total - 1) + 2}"] button`)
			?.focus();
	}

	$effect.pre(() => {
		// The row with the focus goes when a game is deleted and the list gets shorter.
		if (total === 0) return;
		const row = document.activeElement?.closest<HTMLElement>('[aria-rowindex]');
		if (!row || !viewport?.contains(row)) return;
		const index = Number(row.getAttribute('aria-rowindex')) - 2;
		if (index >= total) void tick().then(() => focusRow(index));
	});
</script>

{#snippet player(name: string, elo: number | null, won: boolean, me: boolean)}
	<!-- A long name keeps its beginning, whichever way it is written. -->
	<span dir="auto" class={['truncate', won && 'font-semibold']} title={name}>
		{me ? m.common_you() : name === '?' ? m.games_unknown_player() : name}
	</span>
	{#if elo !== null}
		<span class="hidden shrink-0 text-muted-foreground tabular-nums @3xl:inline">{elo}</span>
	{/if}
{/snippet}

{#snippet cells(game: Game, index: number)}
	<span role="cell" class="truncate text-muted-foreground tabular-nums">
		{game.playedOn ? formatDate(game.playedOn) : ''}
	</span>
	<span role="cell" class="flex min-w-0 items-baseline gap-2">
		{@render player(game.white, game.whiteElo, game.result === '1-0', game.mySide === 'white')}
	</span>
	<span role="cell" class="flex min-w-0 items-baseline gap-2">
		{@render player(game.black, game.blackElo, game.result === '0-1', game.mySide === 'black')}
	</span>
	<span role="cell" class="tabular-nums">
		{#if RESULTS[game.result]}
			<!-- White's half stays on the left. -->
			<span dir="ltr">{RESULTS[game.result]}</span>
		{:else}
			<span class="sr-only">{m.games_no_result()}</span>
		{/if}
	</span>
	<span role="cell" class="hidden gap-2 truncate @3xl:flex">
		{game.speed ? SPEEDS[game.speed] : ''}
		<!-- `3+2` is not text from right to left, even where `1 day` is. -->
		<span dir="auto" class="text-muted-foreground tabular-nums">
			{game.timeControl ? formatTimeControl(game.timeControl) : ''}
		</span>
	</span>
	<span role="cell" class="hidden text-end tabular-nums @3xl:block">{game.moves}</span>
	<span role="cell" class="hidden truncate text-muted-foreground @3xl:block">
		{formatSource(game.source)}
	</span>
	<span role="cell" class="flex items-center justify-end gap-1">
		{#if game.excluded}
			<span class="hidden @3xl:inline" title={m.games_excluded()}>
				<EyeOffIcon class="size-3.5 text-muted-foreground" aria-hidden="true" />
			</span>
			<span class="sr-only">{m.games_excluded()}</span>
		{/if}
		<Button
			variant="ghost"
			size="icon-xs"
			aria-label={m.games_actions_for({
				game: m.games_players({ white: game.white, black: game.black })
			})}
			aria-haspopup="menu"
			aria-expanded={menuOpen && menu?.game.id === game.id}
			onclick={(event) => {
				menu = { game, index, button: event.currentTarget };
				menuOpen = true;
			}}
		>
			<EllipsisIcon />
		</Button>
	</span>
{/snippet}

<ScrollArea
	bind:viewportRef={viewport}
	viewportLabel={m.games_list()}
	orientation="both"
	class="@container min-h-list flex-1 text-sm"
>
	<!-- With large text on a phone the list is wider than the screen and scrolls sideways. -->
	<div
		class="w-max min-w-full"
		role="table"
		aria-label={m.games_table()}
		aria-rowcount={total + 1}
		aria-colcount={COLUMNS.length}
	>
		<div role="rowgroup" class="sticky top-0 z-10 bg-background">
			<div
				role="row"
				aria-rowindex={1}
				bind:offsetHeight={rowHeight}
				class="grid h-9 pointer-coarse:h-12 grid-cols-games-narrow items-center gap-2 border-b px-4 @3xl:gap-4 @3xl:grid-cols-games"
			>
				{#each COLUMNS as { name, sort, wide, class: className } (name)}
					{@const sorted = sort !== undefined && sort === list.filters.sort}
					<div
						role="columnheader"
						aria-sort={sorted ? (list.filters.ascending ? 'ascending' : 'descending') : undefined}
						class={['min-w-0', wide && 'hidden @3xl:block', className]}
					>
						{#if sort}
							<button
								type="button"
								class="flex h-7 max-w-full pointer-coarse:min-h-12 pointer-coarse:min-w-12 items-center gap-1 rounded-sm font-medium outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring"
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
						class={[
							'grid h-9 pointer-coarse:h-12 grid-cols-games-narrow items-center gap-2 border-b px-4 @3xl:gap-4 @3xl:grid-cols-games',
							game?.excluded && 'text-muted-foreground'
						]}
					>
						{#if game}
							{@render cells(game, index)}
						{:else}
							<span role="cell" aria-colspan={COLUMNS.length} class="col-span-full h-2 rounded-sm bg-muted">
								<span class="sr-only">{m.games_loading_row()}</span>
							</span>
						{/if}
					</div>
				{/each}
			</div>
		</div>
	</div>
</ScrollArea>

<DropdownMenu.Root bind:open={menuOpen}>
	{#if menu}
		{@const { game, index, button } = menu}
		<DropdownMenu.Content
			class="w-auto"
			align="end"
			customAnchor={button}
			onCloseAutoFocus={(event) => {
				event.preventDefault();
				focusRow(index);
			}}
		>
			<DropdownMenu.Item onSelect={() => onanalyse(game)}>{m.games_analyze()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => onexclude(game, !game.excluded)}>
				{game.excluded ? m.games_include() : m.games_exclude()}
			</DropdownMenu.Item>
			<DropdownMenu.Item variant="destructive" onSelect={() => ondelete(game)}>
				{m.games_delete()}
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	{/if}
</DropdownMenu.Root>
