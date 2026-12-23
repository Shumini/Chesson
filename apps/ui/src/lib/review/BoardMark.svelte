<!--
	@component
	The seal of the last move on the board, at the corner of the square where the piece now stands (FR-UI-03). Lay it over
	a board in a box of the same size.
-->
<script lang="ts">
	import { centreOf } from '#lib/board/arrow-shape.ts';
	import type { Color, Square } from '#lib/chess/fen.ts';
	import type { Label } from './labels.ts';
	import Seal from './Seal.svelte';

	interface Props {
		kind: Label;
		square: Square;
		orientation: Color;
	}

	let { kind, square, orientation }: Props = $props();

	const centre = $derived(centreOf(square, orientation));
	/** In squares from the top left corner, inside the board at its edges. */
	const x = $derived(Math.min(centre[0] + 0.4, 7.74));
	const y = $derived(Math.max(centre[1] - 0.4, 0.26));
</script>

<div data-slot="board-mark" dir="ltr" class="pointer-events-none absolute inset-0 z-3" aria-hidden="true">
	<span class="absolute" style:left="{x * 12.5}%" style:top="{y * 12.5}%">
		<Seal {kind} class="block size-full" />
	</span>
</div>

<style>
	[data-slot='board-mark'] {
		container-type: inline-size;
	}

	/* Half of a square. */
	span {
		inline-size: 6.25cqi;
		block-size: 6.25cqi;
		translate: -50% -50%;
	}
</style>
