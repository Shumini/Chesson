<!--
	@component
	Lines of an engine, best first, each with its evaluation: those that it finds now, or those that a review keeps.
-->
<script lang="ts">
	import type { ScoreDto as Score } from '#lib/bindings.ts';
	import San from '#lib/chess/San.svelte';
	import { formatScore } from './score.ts';

	interface Props {
		label: string;
		lines: readonly { score: Score; sans: readonly string[] }[];
		/** For how many lines there is room, so that nothing below jumps when more come. */
		room: number;
	}

	let { label, lines, room }: Props = $props();
</script>

<!-- Not read out by itself: it changes all the time. -->
<ol dir="ltr" aria-label={label} class="grid grid-cols-1 text-sm tabular-nums">
	{#each { length: room }, i (i)}
		{@const line = lines[i]}
		<li class="flex h-7 items-center gap-2" aria-hidden={line ? undefined : true}>
			{#if line}
				{@const moves = line.sans.join(' ')}
				<span
					data-slot="score"
					data-ahead={line.score.value >= 0 ? 'white' : 'black'}
					class="min-w-12 shrink-0 rounded-sm px-1 text-center font-semibold"
				>
					{formatScore(line.score)}
				</span>
				<span class="truncate" title={moves}><San text={moves} /></span>
			{/if}
		</li>
	{/each}
</ol>

<style>
	/* The same colours as the evaluation bar, and an edge for the same reason: White's melt into a light page, and
	   Black's into a dark one. */
	[data-slot='score'] {
		outline: 1px solid var(--input);
		outline-offset: -1px;
	}

	[data-slot='score'][data-ahead='white'] {
		background: var(--eval-white);
		color: var(--eval-black);
	}

	[data-slot='score'][data-ahead='black'] {
		background: var(--eval-black);
		color: var(--eval-white);
	}
</style>
