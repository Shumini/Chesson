<!--
	@component
	The moves of a puzzle that the player may know: those that were on the board, or all of them once it is over.
-->
<script lang="ts">
	import San from '#lib/chess/San.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { movesOf } from './format.ts';
	import type { PuzzleOnBoard } from './puzzle-board.svelte.ts';

	interface Props {
		board: PuzzleOnBoard;
	}

	let { board }: Props = $props();

	const { puzzle, at, isOver } = $derived(board);
	const moves = $derived(
		puzzle ? movesOf(puzzle.start, isOver ? puzzle.moves : puzzle.moves.slice(0, at)) : []
	);
</script>

<!-- It has its place from the start, so that nothing moves when the first move comes. -->
<div class="min-h-lh text-sm">
	{#if moves.length > 0}
		<ol dir="ltr" class="flex flex-wrap gap-x-2 tabular-nums" aria-label={m.training_moves()}>
			{#each moves as text, i (i)}
				<li
					aria-current={i + 1 === at ? 'step' : undefined}
					class={i + 1 === at ? 'font-bold' : 'text-muted-foreground'}
				>
					<San {text} />
				</li>
			{/each}
		</ol>
	{/if}
</div>
