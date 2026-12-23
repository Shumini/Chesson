<!--
	@component
	The promotion chooser: a column of pieces on the promotion file, one per square. The first choice, the queen,
	lies on the promotion square and the rest run from there into the board, so nothing else is covered
	(FR-APP-16, FR-UI-02). Place it inside the board's square surface.

	It is modal: it takes the focus, the arrows and Tab stay inside, and Escape or a press anywhere else cancels.
	On the board that press goes on to the square, so it can pick up another piece. Outside the board it does nothing
	more: Undo would otherwise take back the move before the promotion as well.
-->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import type { PromotionRole } from '#lib/board/moves.ts';
	import { pieceImage, type PiecePalette, type PieceSet } from '#lib/board/theme.ts';
	import { orderedSquares, type Color, type Square } from '#lib/chess/fen.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** The square the pawn promotes on. */
		square: Square;
		/** Pieces on offer, in the order they are shown from the promotion square. */
		choices: readonly PromotionRole[];
		/** Side that promotes. */
		color: Color;
		/** Side shown at the bottom of the board. */
		orientation: Color;
		pieceSet: PieceSet;
		palette: PiecePalette;
		onchoose: (role: PromotionRole) => void;
		oncancel: () => void;
	}

	let { square, choices, color, orientation, pieceSet, palette, onchoose, oncancel }: Props = $props();

	const ROLE_LABELS: Record<PromotionRole, string> = {
		q: m.board_queen(),
		r: m.board_rook(),
		b: m.board_bishop(),
		n: m.board_knight()
	};

	let picker = $state<HTMLDivElement>();

	const index = $derived(orderedSquares(orientation).indexOf(square));
	const column = $derived((index % 8) + 1);
	/** Whether the promotion square is on the top edge of the screen; the choices then run downwards. */
	const atTop = $derived(index < 8);

	/** Focuses the first choice, and gives the focus back when the chooser goes, unless it has moved on. */
	const holdFocus: Attachment<HTMLElement> = (element) => {
		const before = document.activeElement;
		// Without a focus ring for a pawn moved by pointer: browsers show one when nothing had the focus before.
		const focusVisible = before?.matches(':focus-visible') ?? false;
		element.querySelector('button')?.focus({ preventScroll: true, focusVisible } as FocusOptions);
		return () => {
			const active = document.activeElement;
			const lost = active === null || active === document.body || element.contains(active);
			if (lost && before instanceof HTMLElement) before.focus({ preventScroll: true });
		};
	};

	function isOutside(target: EventTarget | null): boolean {
		return target instanceof Node && !picker?.contains(target);
	}

	function onpress(event: MouseEvent) {
		if (!isOutside(event.target)) return;
		const board = picker?.closest('[data-slot="chessboard"]');
		if (board?.contains(event.target as Node)) {
			// Chessground acts on the press itself, so the pawn has to be back before that.
			if (event.type === 'pointerdown') oncancel();
			return;
		}
		event.preventDefault();
		event.stopPropagation();
		if (event.type === 'click') oncancel();
	}

	function moveFocus(step: 1 | -1) {
		const buttons = [...(picker?.querySelectorAll('button') ?? [])];
		const current = buttons.findIndex((button) => button === document.activeElement);
		buttons[(current + step + buttons.length) % buttons.length]?.focus();
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') oncancel();
		else if (event.key === 'Tab') moveFocus(event.shiftKey ? -1 : 1);
		else if (event.key === 'ArrowDown') moveFocus(atTop ? 1 : -1);
		else if (event.key === 'ArrowUp') moveFocus(atTop ? -1 : 1);
		else return;
		event.preventDefault();
	}
</script>

<svelte:window onpointerdowncapture={onpress} onmousedowncapture={onpress} onclickcapture={onpress} />

<!--
	The board's 64 squares as a grid. White has a1 on the left in every language, so it never mirrors.
	The chooser has the colour of a light square in every appearance, because both sides' pieces read well on it.
-->
<div dir="ltr" class="pointer-events-none absolute inset-0 z-20 grid grid-cols-8 grid-rows-8">
	<div
		bind:this={picker}
		{@attach holdFocus}
		role="dialog"
		aria-modal="true"
		aria-label={m.board_promote()}
		tabindex="-1"
		style:grid-column={column}
		style:grid-row={atTop ? `1 / span ${choices.length}` : `span ${choices.length} / -1`}
		class={[
			'pointer-events-auto relative flex rounded-sm bg-board-light shadow-3',
			// The outline lies inside, because the board cuts off what reaches over its edge.
			'after:pointer-events-none after:absolute after:inset-0 after:rounded-sm after:ring-2 after:ring-board-coord-halo after:ring-inset',
			atTop ? 'flex-col' : 'flex-col-reverse'
		]}
		{onkeydown}
		onfocusout={(event) => {
			if (isOutside(event.relatedTarget)) oncancel();
		}}
	>
		{#each choices as role (role)}
			<button
				type="button"
				data-slot="promotion-choice"
				class="aspect-square w-full rounded-sm hover:bg-board-highlight focus-visible:relative focus-visible:z-10"
				aria-label={ROLE_LABELS[role]}
				onclick={() => onchoose(role)}
			>
				<img src={pieceImage(pieceSet, palette, color, role)} alt="" draggable="false" class="size-full" />
			</button>
		{/each}
	</div>
</div>
