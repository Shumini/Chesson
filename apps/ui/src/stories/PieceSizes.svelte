<!--
	Story harness: a board with all twelve pieces at each size per square, in each palette (FR-UI-05).
-->
<script lang="ts">
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { PALETTE_NAMES, PIECE_PALETTES, type BoardTheme, type PiecePalette } from '#lib/board/theme.ts';
	import { START } from './chessboard-positions.ts';

	/** Pixels per square. */
	const SIZES = [24, 32, 48];
	/** Both edges of the board's frame. */
	const FRAME = 8;
	const BOARDS: Record<PiecePalette, BoardTheme> = {
		'ivory-walnut': 'tournament',
		'pearl-graphite': 'lagoon',
		'cream-burgundy': 'maple'
	};
</script>

<div class="flex flex-col gap-6">
	{#each PIECE_PALETTES as palette (palette)}
		<section class="flex flex-col gap-2">
			<h2 class="font-semibold">{PALETTE_NAMES[palette]}</h2>
			<div class="flex flex-wrap items-end gap-4">
				{#each SIZES as size (size)}
					<figure class="flex flex-col gap-1">
						<div style:width="{size * 8 + FRAME}px" data-size={size}>
							<Chessboard fen={START.fen} board={BOARDS[palette]} {palette} viewOnly />
						</div>
						<figcaption class="text-sm text-muted-foreground">{size} px</figcaption>
					</figure>
				{/each}
			</div>
		</section>
	{/each}
</div>
