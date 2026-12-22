<!--
	@component
	The layout of every board screen (Review, Train, Analyze), from the art direction's window rules (C-9,
	NFR-USE-06): the board is the largest square that fits, beside a panel of 320 to 560 px in landscape
	windows or above a panel at least 320 px tall in portrait ones, whichever gives the bigger board. Width
	past the panel's maximum goes to the margins. The board snaps down to a multiple of 8 px, so inside its
	4 px frame every square is a whole pixel. Margins are 16 px in windows under 600 px wide or 480 px tall,
	32 px from 1600 px wide and 24 px otherwise; windows under 480 px tall (phones held sideways) let the
	panel shrink to 240 px. The layout follows its own box, not the device, so it works in any window,
	split screen or story.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		/** The board, sized to fill its square cell. */
		board: Snippet;
		/** The side panel: beside the board it is as tall as the board and scrolls inside itself; under the
		 * board it is at least as tall as the space left and grows with its content. */
		panel: Snippet;
		/** Accessible names of the two landmarks. */
		boardLabel?: string;
		panelLabel?: string;
	}

	let { board, panel, boardLabel = 'Board', panelLabel = 'Panel' }: Props = $props();
</script>

<div data-slot="board-screen">
	<main data-slot="board-screen-grid">
		<section aria-label={boardLabel} data-slot="board-screen-board">
			{@render board()}
		</section>
		<aside aria-label={panelLabel} data-slot="board-screen-panel">
			{@render panel()}
		</aside>
	</main>
</div>

<style>
	[data-slot='board-screen'] {
		container-type: size;
		block-size: 100%;
		inline-size: 100%;
		/* In portrait the panel grows with its content and the screen scrolls; in landscape nothing does. */
		overflow-y: auto;
	}

	[data-slot='board-screen-grid'] {
		--margin: var(--spacing-6);
		--gap: var(--spacing-6);
		--panel-min: var(--width-panel-min);
		--panel-max: var(--width-panel-max);
		--frame: var(--spacing-2); /* the board's 4 px frame on both sides */
		--inner-w: calc(100cqw - 2 * var(--margin));
		--inner-h: calc(100cqh - 2 * var(--margin));
		/* Landscape: the board beside the panel, as tall as the window allows. */
		--board: calc(
			round(down, min(var(--inner-h), var(--inner-w) - var(--gap) - var(--panel-min)) - var(--frame), 8px) +
				var(--frame)
		);

		display: grid;
		grid-template-columns: var(--board) minmax(var(--panel-min), var(--panel-max));
		grid-template-rows: var(--board);
		gap: var(--gap);
		justify-content: center;
		align-content: center;
		min-block-size: 100%;
		padding: var(--margin);
	}

	[data-slot='board-screen-board'] {
		inline-size: var(--board);
		block-size: var(--board);
	}

	[data-slot='board-screen-panel'] {
		display: flex;
		flex-direction: column;
		min-block-size: 0;
		min-inline-size: 0;
	}

	/* Portrait: the board on top, full width, and the panel under it. */
	@container (orientation: portrait) {
		[data-slot='board-screen-grid'] {
			--board: calc(
				round(down, min(var(--inner-w), var(--inner-h) - var(--gap) - var(--panel-min)) - var(--frame), 8px) +
					var(--frame)
			);

			grid-template-columns: var(--board);
			grid-template-rows: var(--board) minmax(var(--panel-min), 1fr);
			align-content: start;
		}
	}

	/* Short windows (phones held sideways, split screens): a narrower panel, smaller margins. */
	@container (height < 480px) {
		[data-slot='board-screen-grid'] {
			--panel-min: var(--width-panel-min-short);
		}
	}

	@container (width < 600px) or (height < 480px) {
		[data-slot='board-screen-grid'] {
			--margin: var(--spacing-4);
		}
	}

	@container (width >= 1600px) {
		[data-slot='board-screen-grid'] {
			--margin: var(--spacing-8);
		}
	}
</style>
