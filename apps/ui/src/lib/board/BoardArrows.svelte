<!--
  The arrows and circles on the board: the engine's, and those that the player draws. Chessground reads the player's
  mouse, but this draws them, because chessground's own arrows are straight for a knight and end in a sharp head.
  All arrows have one shape and size. Their colour tells them apart.
-->
<script lang="ts">
	import {
		ARROW_EDGE,
		ARROW_WIDTH,
		arrowShape,
		centreOf,
		CIRCLE_RADIUS,
		CIRCLE_WIDTH
	} from '#lib/board/arrow-shape.ts';
	import type { Color, Square } from '#lib/chess/fen.ts';

	export interface Drawing {
		orig: Square;
		/** Without it, or with the same square, a circle. */
		dest?: Square | undefined;
		color: string;
		/** The colour of the thin line around it. */
		edge: string;
		/** Of the whole drawing, so that the pieces under it show through. */
		opacity: string;
	}

	interface Props {
		drawings: readonly Drawing[];
		orientation: Color;
	}

	let { drawings, orientation }: Props = $props();
</script>

<svg
	data-slot="board-arrows"
	viewBox="0 0 8 8"
	aria-hidden="true"
	class="pointer-events-none absolute inset-0 z-2 size-full"
>
	{#each drawings as { orig, dest, color, edge, opacity }, i (i)}
		{#if dest && dest !== orig}
			{@const { shaft, head, rounding } = arrowShape(orig, dest, orientation, ARROW_WIDTH)}
			<g
				data-slot="board-arrow"
				data-move="{orig}{dest}"
				stroke={color}
				stroke-linejoin="round"
				stroke-linecap="round"
				style:opacity
			>
				<path d={shaft} fill="none" stroke={edge} stroke-width={ARROW_WIDTH + 2 * ARROW_EDGE} />
				<path d={head} fill={edge} stroke={edge} stroke-width={rounding + 2 * ARROW_EDGE} />
				<path d={shaft} fill="none" stroke-width={ARROW_WIDTH} />
				<path d={head} fill={color} stroke-width={rounding} />
			</g>
		{:else}
			{@const [cx, cy] = centreOf(orig, orientation)}
			<g data-slot="board-circle" fill="none" style:opacity>
				<circle {cx} {cy} r={CIRCLE_RADIUS} stroke={edge} stroke-width={CIRCLE_WIDTH + 2 * ARROW_EDGE} />
				<circle {cx} {cy} r={CIRCLE_RADIUS} stroke={color} stroke-width={CIRCLE_WIDTH} />
			</g>
		{/if}
	{/each}
</svg>
