<!--
	@component
	The puzzle of the day (FR-TOD-08), on a small board. It is no part of the plan, so it stays quiet beside it.
-->
<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import XIcon from '@lucide/svelte/icons/x';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { sideToMove } from '#lib/chess/fen.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { DailyPuzzle } from './format.ts';

	interface Props {
		puzzle: DailyPuzzle;
		/** Puts it on the board in Train. */
		onsolve: () => void;
	}

	let { puzzle, onsolve }: Props = $props();

	const id = $props.id();
	const turn = $derived(sideToMove(puzzle.fen));
	const move = $derived({ from: puzzle.uci.slice(0, 2), to: puzzle.uci.slice(2, 4) });
</script>

<section
	aria-labelledby="{id}-title"
	data-slot="daily-puzzle"
	class="flex flex-wrap items-start gap-3 rounded-lg bg-card p-4 text-sm text-card-foreground shadow-2"
>
	<!-- Train has the position for a screen reader. -->
	<div class="w-board-thumbnail max-w-full shrink-0" aria-hidden="true" inert>
		<Chessboard fen={puzzle.fen} orientation={turn} lastMove={move} viewOnly />
	</div>
	<div class="grid min-w-32 flex-1 justify-items-start gap-2">
		<h2 id="{id}-title" class="text-base font-semibold">{m.today_daily()}</h2>
		{#if puzzle.solved === null}
			<p>{turn === 'w' ? m.today_daily_white() : m.today_daily_black()}</p>
			<Button variant="outline" onclick={onsolve}>{m.today_daily_solve()}</Button>
		{:else}
			<p class="flex items-center gap-1">
				{#if puzzle.solved}
					<CheckIcon class="size-4 shrink-0 text-primary-ink" aria-hidden="true" />
					{m.today_daily_solved()}
				{:else}
					<XIcon class="size-4 shrink-0 text-destructive" aria-hidden="true" />
					{m.today_daily_missed()}
				{/if}
			</p>
			<p class="text-muted-foreground">{m.today_daily_next()}</p>
		{/if}
	</div>
</section>
