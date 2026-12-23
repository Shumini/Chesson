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
<ol dir="ltr" aria-label={label} class="grid grid-cols-1 gap-1 text-sm tabular-nums">
	{#each { length: room }, i (i)}
		{@const line = lines[i]}
		<li class="flex h-7 items-center gap-2" aria-hidden={line ? undefined : true}>
			{#if line}
				{@const moves = line.sans.join(' ')}
				<span
					data-slot="score"
					data-ahead={line.score.value >= 0 ? 'white' : 'black'}
					class="min-w-12 shrink-0 rounded-sm px-2 text-center font-bold"
				>
					{formatScore(line.score)}
				</span>
				<!-- The best line is bold, and its arrow on the board has a colour of its own. -->
				<span class={['truncate', i === 0 ? 'font-semibold' : 'text-muted-foreground']} title={moves}>
					<San text={moves} />
				</span>
			{/if}
		</li>
	{/each}
</ol>

<style>
	/* Light where White is better and dark where Black is, like the evaluation bar. */
	[data-slot='score'][data-ahead='white'] {
		background: var(--score-white);
		color: var(--eval-black);
	}

	[data-slot='score'][data-ahead='black'] {
		background: var(--eval-black);
		color: var(--eval-white);
	}

	/* In high contrast a badge has the colour of the panel, so a line goes around it. */
	:global([data-contrast='more']) [data-slot='score'] {
		outline: 1px solid var(--input);
		outline-offset: -1px;
	}
</style>
