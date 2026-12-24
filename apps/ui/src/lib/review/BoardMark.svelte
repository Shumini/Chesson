<!--
	@component
	The sign of the last move on the board, at the corner of the square where the piece now stands (FR-UI-03). Lay it over
	a board in a box of the same size.
-->
<script lang="ts">
	import { centreOf } from '#lib/board/arrow-shape.ts';
	import type { Color, Square } from '#lib/chess/fen.ts';
	import { MARK_FILLS, type Mark } from './labels.ts';

	interface Props {
		mark: Mark;
		square: Square;
		orientation: Color;
	}

	let { mark, square, orientation }: Props = $props();

	const centre = $derived(centreOf(square, orientation));
	/** In squares from the top left corner, inside the board at its edges. */
	const x = $derived(Math.min(centre[0] + 0.42, 7.78));
	const y = $derived(Math.max(centre[1] - 0.42, 0.22));
</script>

<div data-slot="board-mark" dir="ltr" class="pointer-events-none absolute inset-0 z-3" aria-hidden="true">
	<span
		class={['absolute grid place-items-center rounded-full text-background', MARK_FILLS[mark.label]]}
		style:left="{x * 12.5}%"
		style:top="{y * 12.5}%"
	>
		{mark.sign}
	</span>
</div>

<style>
	[data-slot='board-mark'] {
		container-type: inline-size;
	}

	/* 40% of a square. */
	span {
		inline-size: 5cqi;
		block-size: 5cqi;
		translate: -50% -50%;
		font-size: 2.9cqi;
		font-weight: var(--font-weight-bold);
		line-height: 1;
		box-shadow: 0 0 0 0.25cqi var(--background);
	}
</style>
