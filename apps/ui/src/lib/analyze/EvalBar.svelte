<!--
	@component
	The evaluation bar (FR-ANA-01): White's part of it is as big as White's chance to win. It stands beside the board, or
	lies above it where it is wider than high. White's part is at White's side of the board.
-->
<script lang="ts">
	import type { Color } from '#lib/chess/fen.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Evaluation } from './score.ts';

	interface Props {
		/** `null` until the engine has said something. */
		evaluation: Evaluation | null;
		orientation: Color;
	}

	let { evaluation, orientation }: Props = $props();

	// In whole percents, because each change moves the bar for a moment, and the engine changes its mind all the time.
	const percent = $derived(Math.round(evaluation?.whitePercent ?? 50));
	const isWhiteAhead = $derived((evaluation?.whitePercent ?? 50) >= 50);
</script>

<!-- White is at the bottom, or on the left where the bar lies above the board. The board isn't mirrored, so neither is
     the bar. -->
<div
	role="meter"
	dir="ltr"
	aria-label={m.engine_evaluation()}
	aria-valuemin={0}
	aria-valuemax={100}
	aria-valuenow={percent}
	aria-valuetext={evaluation?.text ?? m.engine_not_evaluated()}
	data-slot="eval-bar"
	data-flipped={orientation === 'b' || undefined}
	data-ahead={isWhiteAhead ? 'white' : 'black'}
>
	<div data-slot="eval-bar-white" style:--share="{percent}%"></div>
	{#if evaluation}
		<span aria-hidden="true" class="text-xs font-semibold tabular-nums">{evaluation.short}</span>
	{/if}
</div>

<style>
	[data-slot='eval-bar'] {
		container-type: size;
		position: relative;
		overflow: hidden;
		block-size: 100%;
		inline-size: 100%;
		border-radius: var(--radius-sm);
		background: var(--eval-black);

		/* Black's part would melt into a dark page, and White's into a light one. */
		&::after {
			position: absolute;
			inset: 0;
			border: 1px solid var(--input);
			border-radius: inherit;
			content: '';
		}
	}

	[data-slot='eval-bar-white'] {
		position: absolute;
		inset: auto 0 0;
		block-size: var(--share);
		background: var(--eval-white);
		transition: block-size var(--duration-slow) var(--ease-out);

		[data-flipped] & {
			inset: 0 0 auto;
		}
	}

	/* The number stands in the part of the side that is ahead, at its end of the bar. */
	span {
		position: absolute;
		inset-inline: 0;
		text-align: center;
	}

	[data-ahead='white'] > span {
		inset-block-end: var(--spacing-1);
		color: var(--eval-black);
	}

	[data-ahead='black'] > span,
	[data-flipped][data-ahead='white'] > span {
		inset-block: var(--spacing-1) auto;
	}

	[data-ahead='black'] > span {
		color: var(--eval-white);
	}

	[data-flipped][data-ahead='black'] > span {
		inset-block: auto var(--spacing-1);
	}

	@container (orientation: landscape) {
		[data-slot='eval-bar-white'],
		[data-flipped] [data-slot='eval-bar-white'] {
			inset: 0 auto 0 0;
			block-size: 100%;
			inline-size: var(--share);
			transition-property: inline-size;
		}

		span {
			display: none;
		}
	}
</style>
