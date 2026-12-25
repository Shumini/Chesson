<!--
	@component
	The moves of an analysis (FR-ANA-03): the main line in rows of two, and below a move what is said about it and the
	side lines that begin there. The move on the board is marked. One of the moves takes the keyboard's focus; from there
	the arrow keys go through the game, as they do everywhere on the screen.
-->
<script lang="ts">
	import San from '#lib/chess/San.svelte';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { GLYPH_OF, LABELS, type Label } from '#lib/review/labels.ts';
	import Seal from '#lib/review/Seal.svelte';
	import { GLYPHS, movesById, numbered, toRows, type Study, type Token } from './move-rows.ts';

	interface Props {
		study: Study;
		/** The move on the board. */
		at: number;
		/** The kinds that a review found, by the moves' ids. A sign in the game's PGN stays beside them if it says more. */
		kinds?: ReadonlyMap<number, Label>;
		onselect: (id: number) => void;
		/** Opens the actions for a move, at this element. */
		onactions: (id: number, element: HTMLElement) => void;
	}

	let { study, at, kinds, onselect, onactions }: Props = $props();

	const moves = $derived(movesById(study));
	const rows = $derived(toRows(study));

	let viewport = $state<HTMLElement | null>(null);

	/** Scrolls to the move on the board and returns it. `scrollIntoView` would also scroll the screen around the list. */
	function showCurrent(viewport: HTMLElement): HTMLElement | null {
		const move = viewport.querySelector<HTMLElement>(`[data-move="${at}"]`);
		if (!move) {
			viewport.scrollTop = 0;
			return null;
		}
		const [box, list] = [move.getBoundingClientRect(), viewport.getBoundingClientRect()];
		if (box.top < list.top) viewport.scrollTop -= list.top - box.top;
		else if (box.bottom > list.bottom) viewport.scrollTop += box.bottom - list.bottom;
		return move;
	}

	$effect(() => {
		void study;
		const list = viewport;
		if (!list) return;
		const move = showCurrent(list);
		// The focus goes along if it is on a move.
		if (list.contains(document.activeElement) && document.activeElement !== list)
			move?.focus({ preventScroll: true });

		// The list has no size until its tab is open, and nothing scrolls it before. When it gets smaller, the move stays in
		// view, unless the player has scrolled away from it. Each move has an observer of its own: one that saw the list
		// before its tab closed doesn't notice when it is as large as before.
		let height = list.clientHeight;
		const observer = new ResizeObserver(() => {
			const before = height;
			height = list.clientHeight;
			const move = list.querySelector(`[data-move="${at}"]`)?.getBoundingClientRect();
			if (!move || height === 0) return;
			const { top } = list.getBoundingClientRect();
			const wasInView = move.top >= top - 1 && move.bottom <= top + before + 1;
			if (before === 0 || wasInView) showCurrent(list);
		});
		observer.observe(list);
		return () => observer.disconnect();
	});
</script>

{#snippet button(id: number, label: string)}
	{@const move = moves.get(id)!}
	{@const kind = kinds?.get(id)}
	{@const code = move.glyphs.find((code) => code in GLYPHS)}
	{@const glyph = kind && code === GLYPH_OF[kind] ? undefined : GLYPHS[code ?? 0]}
	<button
		type="button"
		data-move={id}
		tabindex={id === at || (at === 0 && id === study.moves[0]!.children[0]) ? 0 : -1}
		aria-current={id === at ? 'step' : undefined}
		class={[
			'min-h-7 min-w-7 pointer-coarse:min-h-12 pointer-coarse:min-w-touch rounded-sm px-1 text-start outline-none focus-visible:ring-3 focus-visible:ring-ring',
			id === at ? 'bg-primary font-semibold text-primary-foreground' : 'hover:bg-muted'
		]}
		onclick={() => onselect(id)}
		oncontextmenu={(event) => {
			event.preventDefault();
			onselect(id);
			onactions(id, event.currentTarget);
		}}
	>
		{#if kind}<span title={LABELS[kind]} aria-hidden="true">
				<Seal {kind} class="me-1 size-seal align-text-bottom" />
			</span>{/if}<San text={label} />{#if kind}<span class="sr-only">
				&nbsp;{LABELS[kind]}
			</span>{/if}{#if glyph}<span aria-hidden="true">
				{glyph.sign}
			</span><span class="sr-only">
				{glyph.name}
			</span>{/if}
	</button>
{/snippet}

{#snippet sideLine(tokens: Token[])}
	{#each tokens as token, i (i)}
		{#if token.kind === 'move'}
			{@render button(token.id, token.label)}
		{:else if token.kind === 'comment'}
			<span dir="auto" class="px-1 text-muted-foreground">{token.text}</span>
		{:else}
			<span class="text-muted-foreground">{token.kind === 'open' ? '(' : ')'}</span>
		{/if}
	{/each}
{/snippet}

<ScrollArea class="min-h-moves flex-1 contain-size" bind:viewportRef={viewport}>
	<!-- Moves are written from left to right in every language. What only screen readers read is placed within the list, or it
	     would make the card longer. -->
	<ol
		dir="ltr"
		aria-label={m.analysis_moves()}
		class="relative grid grid-cols-move-pairs items-baseline gap-x-1 pe-3 text-sm tabular-nums"
	>
		{#each rows as row (row.kind === 'pair' ? `${row.white}-${row.black}` : `after-${row.after}`)}
			{#if row.kind === 'pair'}
				<li class="contents">
					<span class="pe-1 text-end text-muted-foreground">{row.number}.</span>
					{#if row.white === 'before'}
						<span class="px-1 text-muted-foreground">…</span>
					{:else}
						{@render button(row.white, moves.get(row.white)!.san)}
					{/if}
					{#if row.black === null}
						<span></span>
					{:else}
						{@render button(row.black, moves.get(row.black)!.san)}
					{/if}
				</li>
			{:else}
				<li class="col-span-full my-1 grid gap-1 border-s-2 ps-2">
					{#if row.comment}
						<p dir="auto" class="px-1 wrap-break-word">{row.comment}</p>
					{/if}
					{#each row.lines as line (line.id)}
						<div
							role="group"
							class="flex flex-wrap items-baseline"
							aria-label={m.analysis_side_line({ move: numbered(moves, moves.get(line.id)!) })}
						>
							{@render sideLine(line.tokens)}
						</div>
					{/each}
				</li>
			{/if}
		{/each}
	</ol>
</ScrollArea>
