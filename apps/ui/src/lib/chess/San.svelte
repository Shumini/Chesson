<!--
	@component
	Moves in figurine notation (FR-UI-04): each letter of a piece is drawn as the silhouette of that piece. The letters
	stay in the text, for screen readers and for copying.
-->
<script lang="ts">
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { pieceImage, type PieceRole, type PieceSet } from '#lib/board/theme.ts';

	interface Props {
		/** One or more moves in standard algebraic notation. */
		text: string;
		/** Normally the one of the boards. */
		pieceSet?: PieceSet;
	}

	let { text, pieceSet = boardLook.current.pieceSet }: Props = $props();

	const parts = $derived(text.split(/([KQRBN])/));
	const figure = (letter: string) =>
		`url("${pieceImage(pieceSet, boardLook.current.palette, 'b', letter.toLowerCase() as PieceRole)}")`;
</script>

{#each parts as part, i (i)}{#if i % 2 === 1}<span data-slot="figurine" style:mask-image={figure(part)}>
			{part}
		</span>{:else}{part}{/if}{/each}

<style>
	/* Inline, so that the letter and what follows it are one word. */
	[data-slot='figurine'] {
		padding-inline: 0.16em;
		background: currentcolor;
		mask-position: center;
		mask-repeat: no-repeat;
		mask-size: auto 1.35em; /* a piece leaves room around itself */
		-webkit-text-fill-color: transparent;
	}

	/* Where a line is cut short, WebKit would draw the three dots over half a piece. */
	:global(.truncate) [data-slot='figurine'] {
		display: inline-block;
	}
</style>
