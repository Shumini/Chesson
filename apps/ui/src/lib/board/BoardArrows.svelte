<!--
  The arrows and circles on the board: the engine's, and those that the player draws. Chessground reads the player's
  mouse, but this draws them, because chessground's own arrows are straight for a knight and end in a sharp head.
-->
<script lang="ts">
	import { arrowShape, centreOf } from '#lib/board/arrow-shape.ts';
	import type { Color, Square } from '#lib/chess/fen.ts';

	export interface Drawing {
		orig: Square;
		/** Without it, or with the same square, a circle. */
		dest?: Square | undefined;
		color: string;
		opacity: number;
		/** Of the line, in squares. */
		width: number;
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
	{#each drawings as { orig, dest, color, opacity, width }, i (i)}
		{#if dest && dest !== orig}
			{@const { shaft, head, rounding } = arrowShape(orig, dest, orientation, width)}
			<g data-slot="board-arrow" data-move="{orig}{dest}" stroke={color} stroke-linejoin="round" {opacity}>
				<path d={shaft} fill="none" stroke-width={width} stroke-linecap="round" />
				<path d={head} fill={color} stroke-width={rounding} />
			</g>
		{:else}
			{@const [cx, cy] = centreOf(orig, orientation)}
			<circle
				data-slot="board-circle"
				{cx}
				{cy}
				r="0.45"
				fill="none"
				stroke={color}
				stroke-width="0.06"
				{opacity}
			/>
		{/if}
	{/each}
</svg>
