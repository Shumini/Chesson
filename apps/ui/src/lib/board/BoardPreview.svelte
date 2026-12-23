<!--
	@component
	A few squares and pieces, to choose a look by (FR-APP-09). It is a picture: the text beside it names the look.
-->
<script lang="ts">
	import { pieceImage, type BoardTheme, type PiecePalette, type PieceRole, type PieceSet } from './theme.ts';
	import type { Color } from '#lib/chess/fen.ts';

	interface Props {
		theme: BoardTheme;
		pieceSet: PieceSet;
		palette: PiecePalette;
	}

	let { theme, pieceSet, palette }: Props = $props();

	/** Both colours, each on a light and on a dark square. */
	const PIECES: [Color, PieceRole][] = [
		['b', 'q'],
		['b', 'n'],
		['w', 'n'],
		['w', 'q']
	];
</script>

<div data-board={theme} aria-hidden="true" dir="ltr" class="overflow-hidden rounded-sm ring-1 ring-border">
	<div class="grid grid-cols-4">
		{#each PIECES as [color, role], index (color + role)}
			<div class={index % 2 === 0 ? 'bg-board-light' : 'bg-board-dark'}>
				<img
					src={pieceImage(pieceSet, palette, color, role)}
					alt=""
					draggable="false"
					class="aspect-square w-full"
				/>
			</div>
		{/each}
	</div>
</div>
