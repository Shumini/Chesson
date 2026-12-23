<!--
	@component
	The layout of every board screen (Review, Train, Analyze), from the art direction's window rules (C-9,
	NFR-USE-06): the board is the largest square that fits, beside a panel of 320 to 560 px in landscape
	windows or above a panel at least 320 px tall in portrait ones, whichever gives the bigger board. Width
	past the panel's maximum goes to the margins. The board snaps down to a multiple of 8 px, so inside its
	4 px frame every square is a whole pixel. Margins are 16 px in windows under 600 px wide or 480 px tall,
	32 px from 1600 px wide and 24 px otherwise; windows under 480 px tall (phones held sideways) let the
	panel shrink to 240 px. In landscape windows the player can drag the divider between the two, and the app
	remembers it (FR-APP-11). The layout follows its own box, not the device, so it works in any window,
	split screen or story.

	An evaluation bar stands beside the board, 24 px wide and 8 px away from it. On phones held upright it lies above the
	board, 8 px high, so that the board keeps its width.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { panelWidthAt } from './board-size.ts';
	import { remembered } from './remembered.svelte.ts';

	interface Props {
		/** The board, sized to fill its square cell. */
		board: Snippet;
		/** The evaluation bar, which fills its place beside or above the board. */
		bar?: Snippet;
		/** The side panel: beside the board it is as tall as the board and scrolls inside itself; under the
		 * board it is at least as tall as the space left and grows with its content. */
		panel: Snippet;
		/** Accessible names of the two landmarks. */
		boardLabel?: string;
		panelLabel?: string;
	}

	let { board, bar, panel, boardLabel = m.board_name(), panelLabel = m.board_panel() }: Props = $props();

	/** How far an arrow key moves the divider. The board changes in steps of 8 px. */
	const STEP = 16;

	const panelId = $props.id();

	let screen = $state<HTMLElement>();
	let width = $state(0);
	let height = $state(0);
	/** The width that the panel has, whoever chose it. */
	let panelWidth = $state(0);
	// These elements have the widths that the stylesheet gives, so that they follow the text size and the window.
	let rem = $state(0);
	let least = $state(0);
	let most = $state(0);

	let drag = $state.raw<{ grab: number; width: number; moved: boolean } | null>(null);
	const chosen = $derived(drag?.moved ? drag.width : remembered.panel);

	/** The panel is on the left in a language that is written from right to left. */
	const mirrored = () => getComputedStyle(screen!).direction === 'rtl';

	const within = (width: number) => Math.min(Math.max(width, least), most);

	function startDrag(event: PointerEvent & { currentTarget: HTMLElement }) {
		if (event.button !== 0) return;
		const { left, width } = event.currentTarget.getBoundingClientRect();
		event.currentTarget.setPointerCapture(event.pointerId);
		drag = { grab: event.clientX - (left + width / 2), width: panelWidth, moved: false };
	}

	/** WebKit selects the panel's text while the divider is dragged, whatever `user-select` says. */
	function keepSelection(event: MouseEvent & { currentTarget: HTMLElement }) {
		event.preventDefault();
		event.currentTarget.focus({ preventScroll: true });
	}

	function moveDrag(event: PointerEvent) {
		if (!drag || !screen) return;
		const { left, right } = screen.getBoundingClientRect();
		const x = event.clientX - drag.grab;
		const fromStart = mirrored() ? right - x : x - left;
		const box = { width, height, hasBar: bar !== undefined };
		const panel = panelWidthAt(fromStart, box, rem, { min: least, max: most });
		if (drag.moved || Math.abs(panel - panelWidth) >= 1) drag = { ...drag, width: panel, moved: true };
	}

	function endDrag() {
		// A click that moves nothing leaves the panel as it is.
		if (drag?.moved) remembered.panel = drag.width;
		drag = null;
	}

	const reset = () => (remembered.panel = null);

	function onKeydown(event: KeyboardEvent) {
		if (event.key === (mirrored() ? 'ArrowRight' : 'ArrowLeft')) remembered.panel = within(panelWidth + STEP);
		else if (event.key === (mirrored() ? 'ArrowLeft' : 'ArrowRight'))
			remembered.panel = within(panelWidth - STEP);
		else if (event.key === 'Home') remembered.panel = most;
		else if (event.key === 'End') remembered.panel = least;
		else if (event.key === 'Enter') reset();
		else return;
		event.preventDefault();
	}
</script>

<div data-slot="board-screen" bind:this={screen} bind:clientWidth={width} bind:clientHeight={height}>
	<main
		data-slot="board-screen-grid"
		data-chosen={chosen !== null || undefined}
		data-bar={bar ? true : undefined}
		style:--chosen={chosen === null ? undefined : `${chosen}px`}
	>
		<div class="invisible absolute w-4" bind:clientWidth={rem}></div>
		<div class="invisible absolute" style:inline-size="var(--panel-least)" bind:clientWidth={least}></div>
		<div class="invisible absolute" style:inline-size="var(--panel-most)" bind:clientWidth={most}></div>
		<section aria-label={boardLabel} data-slot="board-screen-board">
			{#if bar}
				<div data-slot="board-screen-bar">{@render bar()}</div>
			{/if}
			<div class="min-w-0">{@render board()}</div>
		</section>
		<!-- A separator that can have the focus is a control: https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/ -->
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
		<div
			role="separator"
			tabindex="0"
			aria-orientation="vertical"
			aria-label={m.board_divider()}
			aria-controls={panelId}
			aria-valuenow={Math.round(panelWidth)}
			aria-valuemin={least}
			aria-valuemax={most}
			aria-valuetext={m.board_panel_width({ pixels: Math.round(panelWidth) })}
			title={m.board_divider_help()}
			data-slot="board-screen-divider"
			class="group place-items-center outline-none"
			onmousedown={keepSelection}
			onpointerdown={startDrag}
			onpointermove={moveDrag}
			onpointerup={endDrag}
			onpointercancel={() => (drag = null)}
			ondblclick={reset}
			onkeydown={onKeydown}
		>
			<div
				class="h-6 w-1 rounded-full bg-input group-hover:bg-muted-foreground group-focus-visible:ring-3 group-focus-visible:ring-ring"
			></div>
		</div>
		<aside id={panelId} aria-label={panelLabel} data-slot="board-screen-panel" bind:clientWidth={panelWidth}>
			{@render panel()}
		</aside>
	</main>
</div>

<style>
	[data-slot='board-screen'] {
		container-type: size;
		block-size: 100%;
		inline-size: 100%;
		/* For a panel whose content needs more room than there is. */
		overflow-y: auto;
	}

	[data-slot='board-screen-grid'] {
		--margin: var(--spacing-6);
		--gap: var(--spacing-6);
		--panel-least: var(--width-panel-min);
		/* The player can't make the board narrower than the narrowest panel. */
		--panel-most: max(
			var(--panel-least),
			min(
				var(--width-panel-max),
				100cqw - 2 * var(--margin) - var(--beside) - var(--gap) - var(--width-panel-min-short)
			)
		);
		--panel-min: var(--panel-least);
		--panel-max: var(--width-panel-max);
		--frame: var(--spacing-2); /* the board's 4 px frame on both sides */
		--beside: 0px; /* what the evaluation bar takes from the board's width, and from its height */
		--above: 0px;
		--slack: 0.02px; /* Chrome's lengths can be a hair too small, which would round the board down by 8 px */
		--inner-w: calc(100cqw - 2 * var(--margin) - var(--beside));
		--inner-h: calc(100cqh - 2 * var(--margin) - var(--above));
		/* Landscape: the board beside the panel, as tall as the window allows. */
		--board: calc(
			round(
					down,
					min(var(--inner-h), var(--inner-w) - var(--gap) - var(--panel-min)) - var(--frame) + var(--slack),
					8px
				) +
				var(--frame)
		);

		display: grid;
		grid-template-columns: calc(var(--beside) + var(--board)) minmax(var(--panel-min), var(--panel-max));
		/* As tall as the board, or taller where large text needs it. The pair stays centred, and the screen scrolls. */
		grid-template-rows: minmax(var(--board), max-content);
		gap: var(--gap);
		justify-content: center;
		align-content: center;
		min-block-size: 100%;
		padding: var(--margin);
	}

	[data-bar] {
		--beside: calc(var(--spacing-6) + var(--spacing-2));
	}

	/* The width that the player gave the panel, as far as the window has room for it. */
	@container not (orientation: portrait) {
		[data-chosen] {
			--panel-min: clamp(var(--panel-least), var(--chosen), var(--panel-most));
			--panel-max: var(--panel-min);
		}
	}

	[data-slot='board-screen-board'] {
		display: grid;
		grid-template-columns: var(--board);
		inline-size: calc(var(--beside) + var(--board));
		block-size: var(--board);

		[data-bar] & {
			grid-template-columns: var(--beside) var(--board);
		}
	}

	[data-slot='board-screen-bar'] {
		inline-size: var(--spacing-6);
	}

	/* It lies in the gap and 2 px over the edges on both sides, which makes it 28 px wide (NFR-A11Y-06). */
	[data-slot='board-screen-divider'] {
		display: grid;
		grid-area: 1 / 2;
		z-index: 1;
		inline-size: calc(var(--gap) + 4px);
		margin-inline-start: calc(-1 * var(--gap) - 2px);
		cursor: col-resize;
		touch-action: none;

		@media (pointer: coarse) {
			display: none;
		}
	}

	[data-slot='board-screen-panel'] {
		grid-area: 1 / 2;
		display: flex;
		flex-direction: column;
		min-block-size: 0;
		min-inline-size: 0;
	}

	/* Portrait: the board on top, full width, and the panel under it. */
	@container (orientation: portrait) {
		[data-slot='board-screen-grid'] {
			/* The screen scrolls, so large text doesn't have to take the board's place. */
			--panel-min: min(var(--panel-least), 320px);
			--board: calc(
				round(
						down,
						min(var(--inner-w), var(--inner-h) - var(--gap) - var(--panel-min)) - var(--frame) + var(--slack),
						8px
					) +
					var(--frame)
			);

			/* The panel is as wide as the board, or wider where the board is small. */
			grid-template-columns: max(var(--beside) + var(--board), min(var(--inner-w), var(--panel-least)));
			justify-items: center;
			grid-template-rows: calc(var(--above) + var(--board)) minmax(var(--panel-min), 1fr);
			align-content: start;
		}

		[data-slot='board-screen-divider'] {
			display: none;
		}

		[data-slot='board-screen-panel'] {
			grid-area: 2 / 1;
			inline-size: 100%;
		}
	}

	/* Short windows (phones held sideways, split screens): a narrower panel, smaller margins. */
	@container (height < 480px) {
		[data-slot='board-screen-grid'] {
			--panel-least: var(--width-panel-min-short);
		}
	}

	@container (width < 600px) or (height < 480px) {
		[data-slot='board-screen-grid'] {
			--margin: var(--spacing-4);
		}
	}

	/* A phone held upright: the board is as wide as it can be, and the bar lies above it. */
	@container (orientation: portrait) and (width < 600px) {
		[data-bar] {
			--beside: 0px;
			--above: var(--spacing-4);

			& [data-slot='board-screen-board'] {
				grid-template: var(--above) var(--board) / var(--board);
				block-size: calc(var(--above) + var(--board));
			}

			& [data-slot='board-screen-bar'] {
				block-size: var(--spacing-2);
				inline-size: 100%;
			}
		}
	}

	@container (width >= 1600px) {
		[data-slot='board-screen-grid'] {
			--margin: var(--spacing-8);
		}
	}
</style>
