<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { BOARD_THEMES, PIECE_PALETTES, PIECE_SETS } from '#lib/board/theme.ts';
	import { CHECK, OPEN_GAME, PROMOTION, START } from './chessboard-positions.ts';
	import ChessboardPositions from './ChessboardPositions.svelte';

	const { Story } = defineMeta({
		title: 'Board/Chessboard',
		component: Chessboard,
		argTypes: {
			orientation: { control: 'inline-radio', options: ['w', 'b'] },
			check: { control: 'boolean' },
			viewOnly: { control: 'boolean' },
			board: { control: 'select', options: BOARD_THEMES },
			pieceSet: { control: 'inline-radio', options: PIECE_SETS },
			palette: { control: 'inline-radio', options: PIECE_PALETTES }
		},
		args: {
			fen: START.fen,
			dests: START.dests,
			orientation: 'w',
			check: false,
			viewOnly: false,
			onmove: fn()
		}
	});

	/** Focuses the keyboard grid; its roving tab stop starts on e2. */
	async function focusGrid(canvasElement: HTMLElement): Promise<HTMLElement> {
		await userEvent.tab();
		const cell = within(canvasElement).getByRole('gridcell', { name: /^e2\b/ });
		await expect(cell).toHaveFocus();
		return cell;
	}

	async function announced(canvasElement: HTMLElement, text: string | RegExp) {
		const status = within(canvasElement).getByRole('status');
		await waitFor(() => expect(status).toHaveTextContent(text));
	}
</script>

{#snippet template(args: ComponentProps<typeof Chessboard>)}
	<div class="w-md">
		<Chessboard {...args} />
	</div>
{/snippet}

<!-- Plays 1. e4 from the keyboard: Enter picks the pawn up, the arrows carry it, Enter drops it. -->
<Story
	name="Default"
	{template}
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('grid', { name: 'Chessboard, white to move' })).toBeVisible();
		await focusGrid(canvasElement);
		await userEvent.keyboard('{Enter}{ArrowUp}{ArrowUp}');
		await expect(canvas.getByRole('gridcell', { name: 'e4, empty, legal move' })).toHaveFocus();
		await userEvent.keyboard('{Enter}');
		await waitFor(() => expect(args.onmove).toHaveBeenCalledWith('e2', 'e4', undefined));
	}}
/>

<Story
	name="Piece selected"
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await focusGrid(canvasElement);
		await userEvent.keyboard('{Enter}');
		await expect(canvas.getByRole('gridcell', { name: 'e2, white pawn, selected' })).toHaveFocus();
		await expect(canvas.getByRole('gridcell', { name: 'e3, empty, legal move' })).toBeInTheDocument();
		await announced(canvasElement, 'White pawn on e2 selected. Moves to e3, e4.');
		// Chessground redraws on the next animation frame.
		await waitFor(() => expect(canvasElement.querySelector('cg-board square.selected')).not.toBeNull());
	}}
/>

<!-- Left open so that the accessibility check scans the dialog. -->
<Story
	name="Promotion dialog open"
	args={{ fen: PROMOTION.fen, dests: PROMOTION.dests }}
	{template}
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		canvas.getByRole('gridcell', { name: /^e7\b/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowUp}{Enter}');
		const dialog = await canvas.findByRole('dialog', { name: 'Promote pawn to' });
		const choices = within(dialog).getAllByRole('button');
		await expect(choices.map((button) => button.getAttribute('aria-label'))).toEqual([
			'Queen',
			'Rook',
			'Bishop',
			'Knight'
		]);
		// The modal dialog takes focus; the move waits for a choice.
		await expect(dialog).toContainElement(document.activeElement as HTMLElement);
		await expect(args.onmove).not.toHaveBeenCalled();
	}}
/>

<!-- A new position cancels the promotion, and coming back to the old one does not reopen it. -->
<Story
	name="Promotion dropped by a new position"
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		canvas.getByRole('gridcell', { name: /^e7\b/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowUp}{Enter}');
		await canvas.findByRole('dialog', { name: 'Promote pawn to' });
		await userEvent.keyboard('n');
		await waitFor(() => expect(canvas.queryByRole('dialog')).not.toBeInTheDocument());
		await expect(canvas.getByRole('grid')).toHaveAccessibleName('Chessboard, white to move');
		await userEvent.click(canvas.getByRole('button', { name: 'Next position' }));
		await expect(canvas.getByRole('gridcell', { name: 'e7, white pawn' })).toBeInTheDocument();
		await expect(canvas.queryByRole('dialog')).not.toBeInTheDocument();
		await expect(args.onmove).not.toHaveBeenCalled();
	}}
>
	{#snippet template(args)}
		<ChessboardPositions {...args} positions={[PROMOTION, START]} />
	{/snippet}
</Story>

<Story
	name="View only"
	args={{ viewOnly: true }}
	{template}
	play={async ({ args, canvasElement }) => {
		await focusGrid(canvasElement);
		await userEvent.keyboard('{Enter}');
		await announced(canvasElement, 'Moves are disabled on this board.');
		await expect(canvasElement.querySelector('cg-board square.selected')).toBeNull();
		await expect(args.onmove).not.toHaveBeenCalled();
	}}
/>

<Story
	name="Flipped"
	args={{ orientation: 'b' }}
	{template}
	play={async ({ canvasElement }) => {
		const cells = within(canvasElement).getAllByRole('gridcell');
		// Black at the bottom: the grid reads from h1 to a8.
		await expect(cells[0]).toHaveAccessibleName('h1, white rook');
		await expect(cells.at(-1)).toHaveAccessibleName('a8, black rook');
		// Arrow keys follow the screen: up moves towards white's side.
		await focusGrid(canvasElement);
		await userEvent.keyboard('{ArrowUp}');
		await expect(within(canvasElement).getByRole('gridcell', { name: 'e1, white king' })).toHaveFocus();
	}}
/>

<Story
	name="In check"
	args={{ fen: CHECK.fen, dests: CHECK.dests, lastMove: CHECK.lastMove, check: true }}
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('grid', { name: 'Chessboard, black to move' })).toBeVisible();
		await waitFor(() => expect(canvasElement.querySelector('cg-board square.check')).not.toBeNull());
		await expect(canvasElement.querySelectorAll('cg-board square.last-move')).toHaveLength(2);
	}}
/>

<Story
	name="With arrows"
	args={{
		fen: OPEN_GAME.fen,
		dests: OPEN_GAME.dests,
		lastMove: OPEN_GAME.lastMove,
		shapes: [
			{ orig: 'b8', dest: 'c6', brush: 'green' },
			{ orig: 'g8', dest: 'f6', brush: 'blue' },
			{ orig: 'e4', brush: 'red' }
		]
	}}
	{template}
	play={async ({ canvasElement }) => {
		// Two arrows and a circle, drawn by chessground's SVG layer.
		await waitFor(() => expect(canvasElement.querySelectorAll('svg line')).toHaveLength(2));
		await expect(canvasElement.querySelectorAll('svg circle')).toHaveLength(1);
	}}
/>
