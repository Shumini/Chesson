<!-- The board's look (FR-UI-01, FR-UI-05): every board theme, palette and piece set, small sizes, and the
     square states and lifted pose, each in all four appearances. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, userEvent, waitFor, within } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import {
		BOARD_PIECES,
		BOARD_THEME_NAMES,
		BOARD_THEMES,
		PALETTE_NAMES,
		PIECE_PALETTES,
		squareTone
	} from '#lib/board/theme.ts';
	import { CAPTURE, OPEN_GAME, START } from './chessboard-positions.ts';

	const { Story } = defineMeta({
		title: 'Board/Looks',
		parameters: { layout: 'padded' }
	});

	/** Waits until chessground has drawn its pieces and every piece knows its square's tone. */
	async function piecesReady(canvasElement: HTMLElement, count: number) {
		await waitFor(() => {
			const pieces = canvasElement.querySelectorAll('cg-board piece[data-tone]');
			expect(pieces).toHaveLength(count);
		});
	}
</script>

<script lang="ts">
	let flipped = $state(false);
</script>

<!-- Verifies: FR-UI-01 -->
<Story
	name="Board themes"
	play={async ({ canvasElement }) => {
		await waitFor(() => expect(canvasElement.querySelectorAll('[data-slot="chessboard"]')).toHaveLength(6));
	}}
>
	<div class="grid grid-cols-3 gap-6">
		{#each BOARD_THEMES as board (board)}
			<figure class="grid w-2xs gap-2">
				<Chessboard fen={OPEN_GAME.fen} lastMove={OPEN_GAME.lastMove} orientation="b" viewOnly {board} />
				<figcaption class="text-sm font-medium">{BOARD_THEME_NAMES[board]}</figcaption>
			</figure>
		{/each}
	</div>
</Story>

<!-- Verifies: FR-UI-05 -->
<Story
	name="Palettes"
	play={async ({ canvasElement }) => {
		await piecesReady(canvasElement, 96);
	}}
>
	<div class="grid grid-cols-3 gap-6">
		{#each PIECE_PALETTES as palette (palette)}
			<figure class="grid w-xs gap-2">
				<Chessboard fen={START.fen} viewOnly {palette} />
				<figcaption class="text-sm font-medium">{PALETTE_NAMES[palette]}</figcaption>
			</figure>
		{/each}
	</div>
</Story>

<!-- Each piece's cast shadow takes the tint of the square it stands on. -->
<!-- Verifies: FR-UI-05 -->
<Story
	name="Shadows follow the square"
	play={async ({ canvasElement }) => {
		await piecesReady(canvasElement, 32);
		for (const piece of canvasElement.querySelectorAll<HTMLElement & { cgKey?: string }>('cg-board piece')) {
			await expect(piece.dataset['tone']).toBe(squareTone(piece.cgKey!));
		}
		await expect(canvasElement.querySelectorAll('piece[data-tone="dark"]')).toHaveLength(16);

		// A moved piece is re-marked on its own: the board is not searched again (NFR-PERF-03).
		const knight = [
			...canvasElement.querySelectorAll<HTMLElement & { cgKey?: string }>('cg-board piece')
		].find((piece) => piece.cgKey === 'g1')!;
		const searches = { count: 0 };
		const querySelectorAll = Element.prototype.querySelectorAll;
		Element.prototype.querySelectorAll = function (this: Element, selector: string) {
			if (selector === BOARD_PIECES) searches.count += 1;
			return querySelectorAll.call(this, selector);
		} as typeof querySelectorAll;
		try {
			// As chessground does when it reuses a piece element for another square.
			knight.cgKey = 'f3';
			knight.style.transform = 'translate(1px, 1px)';
			await waitFor(() => expect(knight.dataset['tone']).toBe('light'));
			await expect(searches.count).toBe(0);
		} finally {
			Element.prototype.querySelectorAll = querySelectorAll;
		}
	}}
>
	<div class="w-lg">
		<Chessboard fen={START.fen} viewOnly />
	</div>
</Story>

<!-- Flipping rebuilds chessground's board; the new pieces still take their squares' tints. -->
<!-- Verifies: FR-UI-05 -->
<Story
	name="Shadows after a flip"
	play={async ({ canvasElement }) => {
		await piecesReady(canvasElement, 32);
		const board = canvasElement.querySelector('cg-board');
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Flip board' }));
		await waitFor(() => expect(canvasElement.querySelector('cg-board')).not.toBe(board));
		await piecesReady(canvasElement, 32);
		for (const piece of canvasElement.querySelectorAll<HTMLElement & { cgKey?: string }>('cg-board piece')) {
			await expect(piece.dataset['tone']).toBe(squareTone(piece.cgKey!));
		}
	}}
>
	<div class="grid w-lg gap-3">
		<Chessboard fen={START.fen} viewOnly orientation={flipped ? 'b' : 'w'} />
		<Button variant="outline" class="justify-self-start" onclick={() => (flipped = !flipped)}>
			Flip board
		</Button>
	</div>
</Story>

<!-- While dragged, the piece swaps to its lifted shadow. A real drag needs trusted pointer events, so the
     story marks the knight as chessground does when a drag starts. -->
<Story
	name="Piece lifted while dragged"
	play={async ({ canvasElement }) => {
		await piecesReady(canvasElement, 32);
		const knight = [
			...canvasElement.querySelectorAll<HTMLElement & { cgKey?: string }>('cg-board piece')
		].find((piece) => piece.cgKey === 'g1');
		knight!.classList.add('dragging');
		// The lifted shadow fades in over --duration-lift.
		await waitFor(() => expect(getComputedStyle(knight!, '::after').opacity).toBe('1'));
	}}
>
	<div class="w-lg">
		<Chessboard fen={START.fen} viewOnly />
	</div>
</Story>

<!-- Last move, a capture ring, legal-move dots and coordinates on highlighted squares. -->
<Story
	name="Square states"
	play={async ({ canvasElement }) => {
		// Pick up the e4 pawn on both boards: legal moves show as a dot (e5) and a capture ring (d5).
		for (const cell of within(canvasElement).getAllByRole('gridcell', { name: /^e4\b/ })) {
			cell.focus();
			await userEvent.keyboard('{Enter}');
		}
		await waitFor(() =>
			expect(canvasElement.querySelectorAll('cg-board square.move-dest.oc')).toHaveLength(2)
		);
		await expect(canvasElement.querySelectorAll('cg-board square.selected')).toHaveLength(2);
	}}
>
	<div class="grid grid-cols-2 gap-6">
		<div class="w-lg">
			<Chessboard fen={CAPTURE.fen} dests={CAPTURE.dests} lastMove={CAPTURE.lastMove} />
		</div>
		<div class="w-lg">
			<Chessboard fen={CAPTURE.fen} dests={CAPTURE.dests} lastMove={CAPTURE.lastMove} board="contrast" />
		</div>
	</div>
</Story>

<!-- Boards for thumbnails and narrow panels. Boards under 480 px hide their coordinates. -->
<Story
	name="Small sizes"
	play={async ({ canvasElement }) => {
		await piecesReady(canvasElement, 96);
	}}
>
	<div class="flex items-start gap-6">
		<div class="w-board-thumbnail"><Chessboard fen={START.fen} viewOnly /></div>
		<div class="w-3xs"><Chessboard fen={START.fen} viewOnly palette="pearl-graphite" /></div>
		<div class="w-xs"><Chessboard fen={START.fen} viewOnly palette="cream-burgundy" board="maple" /></div>
	</div>
</Story>

<!-- cburnett stays as the alternative set; it has no cast shadow. -->
<Story
	name="cburnett pieces"
	play={async ({ canvasElement }) => {
		await waitFor(() => expect(canvasElement.querySelectorAll('cg-board piece')).toHaveLength(32));
	}}
>
	<div class="w-md">
		<Chessboard fen={START.fen} viewOnly pieceSet="cburnett" />
	</div>
</Story>
