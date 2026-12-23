<!--
	@component
	The games of a list as cards (FR-DB-01). Only the cards in view are in the page, so 50,000 games scroll like
	fifty.
-->
<script lang="ts">
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import GameCard from './GameCard.svelte';
	import type { Game, GameList } from './games.svelte.ts';
	import { tick, untrack } from 'svelte';

	interface Props {
		list: GameList;
		/** Opens the game on the Analyze screen. */
		onanalyse: (game: Game) => void | Promise<void>;
		/** Leaves the game out of statistics, or counts it again. */
		onexclude: (game: Game, excluded: boolean) => void;
		ondelete: (game: Game) => void;
	}

	let { list, onanalyse, onexclude, ondelete }: Props = $props();

	/** Cards drawn above and below the ones in view, so that scrolling shows no gap. */
	const MARGIN = 6;

	let viewport = $state<HTMLElement | null>(null);
	let scrollTop = $state(0);
	let height = $state(0);
	/** A card and the gap under it. It follows the text size, the density and the width. */
	let rowHeight = $state(0);

	/** One menu serves every card, so that a card costs no more than what it shows. */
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

	let rowHeightBefore = 0;
	$effect(() => {
		// Cards of another height, after the window changes: the same game stays at the top.
		if (rowHeight === 0) return;
		const top = untrack(() => scrollTop);
		if (viewport && rowHeightBefore > 0) viewport.scrollTop = (top / rowHeightBefore) * rowHeight;
		rowHeightBefore = rowHeight;
	});

	let opening = false;

	/** Opens the game. The second press of a double click does nothing, or it would open the game twice. */
	async function open(game: Game) {
		if (opening) return;
		opening = true;
		try {
			await onanalyse(game);
		} finally {
			opening = false;
		}
	}

	/** Moves the keyboard to the menu's button on this card, or on the last card if there are fewer now. */
	function focusCard(index: number) {
		viewport
			?.querySelector<HTMLElement>(
				`[aria-posinset="${Math.min(index, total - 1) + 1}"] [aria-haspopup="menu"]`
			)
			?.focus();
	}

	$effect.pre(() => {
		// The card with the focus goes when a game is deleted and the list gets shorter.
		if (total === 0) return;
		const card = document.activeElement?.closest<HTMLElement>('[aria-posinset]');
		if (!card || !viewport?.contains(card)) return;
		const index = Number(card.getAttribute('aria-posinset')) - 1;
		if (index >= total) void tick().then(() => focusCard(index));
	});
</script>

<!-- The screen cuts off a ring around the list, so the list shows it inside its edges. -->
<ScrollArea
	bind:viewportRef={viewport}
	viewportLabel={m.games_list()}
	orientation="both"
	class="@container min-h-list flex-1 ring-inset has-[[data-slot=scroll-area-viewport]:focus-visible]:ring-3 has-[[data-slot=scroll-area-viewport]:focus-visible]:ring-ring"
>
	<!-- With large text on a phone the cards are wider than the screen and scroll sideways. -->
	<div class="w-max min-w-full px-4 pt-1 pb-4 @xl:px-6">
		<!-- As high as a card with its gap, which the list needs to know before it draws one. -->
		<div
			class="invisible absolute h-game-narrow @3xl:h-game"
			aria-hidden="true"
			bind:offsetHeight={rowHeight}
		></div>
		<div
			role="list"
			aria-label={m.games_table()}
			class="relative min-w-game"
			style:height="{total * rowHeight}px"
		>
			<div role="presentation" class="absolute inset-x-0 top-0" style:translate="0 {first * rowHeight}px">
				{#each rows as index (index)}
					{@const game = list.row(index)}
					<div
						role="listitem"
						aria-posinset={index + 1}
						aria-setsize={total}
						class="h-game-narrow pb-2 @3xl:h-game"
					>
						{#if game}
							<GameCard
								{game}
								menuOpen={menuOpen && menu?.game.id === game.id}
								onopen={() => open(game)}
								onmenu={(button) => {
									menu = { game, index, button };
									menuOpen = true;
								}}
							/>
						{:else}
							<div class="h-full rounded-lg bg-muted">
								<span class="sr-only">{m.games_loading_row()}</span>
							</div>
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
				focusCard(index);
			}}
		>
			<DropdownMenu.Item onSelect={() => open(game)}>{m.games_analyze()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => onexclude(game, !game.excluded)}>
				{game.excluded ? m.games_include() : m.games_exclude()}
			</DropdownMenu.Item>
			<DropdownMenu.Item variant="destructive" onSelect={() => ondelete(game)}>
				{m.games_delete()}
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	{/if}
</DropdownMenu.Root>
