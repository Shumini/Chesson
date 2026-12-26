<!--
	@component
	Three pieces on a strip of the board, for the screens that greet the player.
-->
<script lang="ts">
	import { DEFAULT_BOARD_THEME, DEFAULT_PALETTE, DEFAULT_PIECE_SET, pieceImage } from '#lib/board/theme.ts';
</script>

<div
	aria-hidden="true"
	data-slot="pieces"
	data-board={DEFAULT_BOARD_THEME}
	class="flex max-w-full shrink-0 items-end rounded-lg bg-board-dark px-4 pt-3 pb-4"
>
	{#each ['b', 'n', 'q'] as const as role (role)}
		<img
			src={pieceImage(DEFAULT_PIECE_SET, DEFAULT_PALETTE, 'w', role)}
			alt=""
			class={['aspect-square h-auto min-w-0', role === 'n' ? 'size-art-large' : 'size-art']}
			draggable="false"
		/>
	{/each}
</div>

<style>
	/* It stands on an edge like the buttons, in the deep tone of its squares. */
	[data-slot='pieces'] {
		box-shadow:
			inset 0 -5px 0 var(--board-coord-halo),
			var(--elevation-2);
	}
</style>
