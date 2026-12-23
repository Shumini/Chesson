<!--
	@component
	The squares of a board for the keyboard and for screen readers: a transparent ARIA grid over what chessground draws.
	The arrow keys, Home and End move between the squares. What a square does is up to the board.
-->
<script lang="ts">
	import { navigateSquare, toRows } from '#lib/board/keyboard.ts';
	import { orderedSquares, type Color, type Square } from '#lib/chess/fen.ts';

	interface Props {
		orientation: Color;
		label: string;
		/** The id of the element that explains the keys. */
		describedby: string;
		/** What a screen reader says about a square. */
		describe: (square: Square) => string;
		/** Enter, Space or a click of a screen reader. */
		onactivate: (square: Square) => void;
		/** Any other key. Returns whether the board used it. */
		onkey?: (event: KeyboardEvent, square: Square) => boolean;
		/** The square that has the keyboard's focus, or gets it next. */
		cursor?: Square;
	}

	let {
		orientation,
		label,
		describedby,
		describe,
		onactivate,
		onkey,
		cursor = $bindable('e2')
	}: Props = $props();

	let grid = $state<HTMLElement>();

	const rows = $derived(toRows(orderedSquares(orientation)));

	const focusCell = (square: Square) =>
		grid?.querySelector<HTMLElement>(`[data-square="${square}"]`)?.focus();

	/** Flipping the board moves the squares under the cells: the focus stays with its square. */
	export function keepFocus(): void {
		if (grid?.contains(document.activeElement)) focusCell(cursor);
	}

	function onKeydown(event: KeyboardEvent, square: Square) {
		if (event.altKey) return;
		const next = navigateSquare(square, event, orientation);
		if (next) {
			cursor = next;
			focusCell(next);
		} else if (event.key === 'Enter' || event.key === ' ') onactivate(square);
		else if (!onkey?.(event, square)) return;
		event.preventDefault();
	}
</script>

<div
	bind:this={grid}
	role="grid"
	dir="ltr"
	aria-label={label}
	aria-describedby={describedby}
	class="pointer-events-none absolute inset-0 z-10 flex flex-col"
>
	<!-- Cells are positional: flipping the board moves squares through them, so they are keyed by index. -->
	{#each rows as row, r (r)}
		<div role="row" class="flex flex-1">
			{#each row as square, c (c)}
				<div
					role="gridcell"
					tabindex={square === cursor ? 0 : -1}
					data-square={square}
					class="flex-1"
					onfocus={() => (cursor = square)}
					onkeydown={(event) => onKeydown(event, square)}
					onclick={() => onactivate(square)}
				>
					<span class="sr-only">{describe(square)}</span>
				</div>
			{/each}
		</div>
	{/each}
</div>
