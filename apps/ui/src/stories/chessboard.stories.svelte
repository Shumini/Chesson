<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fireEvent, fn, userEvent, waitFor, within } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { BOARD_THEMES, PIECE_PALETTES, PIECE_SETS } from '#lib/board/theme.ts';
	import {
		BLACK_PROMOTION,
		CAPTURE,
		CHECK,
		EN_PASSANT,
		OPEN_GAME,
		PROMOTION,
		PROMOTION_CAPTURE,
		START
	} from './chessboard-positions.ts';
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

	/** Plays a pawn to its promotion square from the keyboard and returns the chooser. */
	async function promote(canvasElement: HTMLElement, from: string, keys: string): Promise<HTMLElement> {
		const canvas = within(canvasElement);
		canvas.getByRole('gridcell', { name: new RegExp(`^${from}\\b`) }).focus();
		await userEvent.keyboard(`{Enter}${keys}{Enter}`);
		return canvas.findByRole('dialog', { name: 'Promote pawn to' });
	}

	/** Checks that the choices lie exactly on these squares, the queen first, and that the chooser covers no others. */
	async function expectChoicesOn(canvasElement: HTMLElement, chooser: HTMLElement, squares: string[]) {
		const boxOf = (element: Element) => {
			const { left, top, right, bottom } = element.getBoundingClientRect();
			return [left, top, right, bottom].map(Math.round);
		};
		const cells = squares.map((square) => canvasElement.querySelector(`[data-square="${square}"]`)!);
		const choices = within(chooser).getAllByRole('button');
		await expect(choices.map((button) => button.getAttribute('aria-label'))).toEqual([
			'Queen',
			'Knight',
			'Rook',
			'Bishop'
		]);
		await expect(choices.map(boxOf)).toEqual(cells.map(boxOf));
		const boxes = cells.map(boxOf);
		await expect(boxOf(chooser)).toEqual([
			boxes[0]![0],
			Math.min(...boxes.map((box) => box[1]!)),
			boxes[0]![2],
			Math.max(...boxes.map((box) => box[3]!))
		]);
	}

	/** Takes the piece on `square` with the pawn on `from`, up and to the left, and checks how the piece goes. */
	async function takeAndWatch(canvasElement: HTMLElement, from: string, square: string) {
		const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const board = canvasElement.querySelector('cg-board')!;
		await waitFor(() => expect(board.querySelectorAll('piece')).not.toHaveLength(0));
		const taken = [...board.querySelectorAll<HTMLElement & { cgKey?: string }>('piece')].find(
			(piece) => piece.cgKey === square
		)!;
		const { left, top, width } = taken.getBoundingClientRect();

		/** What chessground marks the piece with, and the animations that this starts. */
		let fading: CSSAnimation[] = [];
		const watcher = new MutationObserver(() => {
			if (taken.classList.contains('fading') && fading.length === 0)
				fading = taken.getAnimations().filter((a): a is CSSAnimation => a instanceof CSSAnimation);
			// Holds them at their end, to look at it.
			for (const animation of fading) {
				animation.pause();
				animation.currentTime = 100;
			}
			if (fading.length > 0) {
				watcher.disconnect();
				const box = taken.getBoundingClientRect();
				end = { left: box.left, top: box.top, width: box.width, opacity: getComputedStyle(taken).opacity };
			}
		});
		let end: { left: number; top: number; width: number; opacity: string } | undefined;
		watcher.observe(taken, { attributeFilter: ['class'] });

		within(canvasElement)
			.getByRole('gridcell', { name: new RegExp(`^${from}\\b`) })
			.focus();
		await userEvent.keyboard('{Enter}{ArrowUp}{ArrowLeft}{Enter}');
		await waitFor(() => expect(taken.isConnected).toBe(false));
		watcher.disconnect();

		if (isStill) return expect(fading).toHaveLength(0);
		await expect(fading.map(({ animationName }) => animationName).sort()).toEqual([
			'captured-fade',
			'captured-shrink'
		]);
		for (const { effect } of fading) await expect(effect!.getTiming().duration).toBe(100);
		await expect(end!.opacity).toBe('0');
		await expect(end!.width).toBeCloseTo(0.9 * width, 0);
		// It stays in the middle of its square.
		await expect(end!.left).toBeCloseTo(left + 0.05 * width, 0);
		await expect(end!.top).toBeCloseTo(top + 0.05 * width, 0);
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

<!--
	The taken pawn fades and shrinks to 90% within 100 ms, while the other one glides for 150 ms. With reduced motion it
	is gone at once.
-->
<!-- Verifies: FR-UI-07, FR-ACC-06 -->
<Story
	name="Capture"
	args={{
		fen: CAPTURE.fen,
		dests: CAPTURE.dests,
		// The answer comes when all is still again.
		onmove: fn(() => new Promise((answer) => setTimeout(answer, 500)))
	}}
	{template}
	play={async ({ args, canvasElement }) => {
		await takeAndWatch(canvasElement, 'e4', 'd5');
		await waitFor(() => expect(args.onmove).toHaveBeenCalledWith('e4', 'd5', undefined));
	}}
/>

<!-- Nothing comes to the square of the pawn. Verifies: FR-UI-07 -->
<Story
	name="Capture en passant"
	args={{
		fen: EN_PASSANT.fen,
		dests: EN_PASSANT.dests,
		onmove: fn(() => new Promise((answer) => setTimeout(answer, 500)))
	}}
	{template}
	play={async ({ args, canvasElement }) => {
		await takeAndWatch(canvasElement, 'e5', 'd5');
		await waitFor(() => expect(args.onmove).toHaveBeenCalledWith('e5', 'd6', undefined));
	}}
/>

<!--
	On a slow computer, the time of the browser's next picture can lie before the start of a slide. The piece then waits
	at its start, and never leaves the board (https://github.com/Shumini/Chesson/issues/130).
-->
<!-- Verifies: FR-UI-07 -->
<Story
	name="Slide that starts late"
	args={{
		// The answer comes when all is still again.
		onmove: fn(() => new Promise((answer) => setTimeout(answer, 1000)))
	}}
	beforeEach={() => {
		const request = window.requestAnimationFrame;
		window.requestAnimationFrame = (draw) => request((time) => draw(time - 300));
		return () => (window.requestAnimationFrame = request);
	}}
	{template}
	play={async ({ args, canvasElement }) => {
		const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const board = canvasElement.querySelector('cg-board')!;
		await waitFor(() => expect(board.querySelectorAll('piece')).toHaveLength(32));

		let slides = 0;
		let isAlwaysOnBoard = true;
		const watcher = new MutationObserver(() => {
			const edges = board.getBoundingClientRect();
			for (const piece of board.querySelectorAll('piece.anim')) {
				const { top, bottom } = piece.getBoundingClientRect();
				slides += 1;
				if (top < edges.top - 1 || bottom > edges.bottom + 1) isAlwaysOnBoard = false;
			}
		});
		watcher.observe(board, { subtree: true, attributeFilter: ['class', 'style'] });

		await focusGrid(canvasElement);
		await userEvent.keyboard('{Enter}{ArrowUp}{ArrowUp}{Enter}');
		await waitFor(() => expect(args.onmove).toHaveBeenCalledWith('e2', 'e4', undefined));
		if (!isStill) await waitFor(() => expect(slides).toBeGreaterThan(0));
		await waitFor(() => expect(board.querySelector('piece.anim')).toBeNull());
		watcher.disconnect();
		await expect(isAlwaysOnBoard).toBe(true);
	}}
/>

<!--
	The chooser opens on the promotion square and runs down the file, over four squares and no more. Left open, here
	and below, so that the accessibility check scans it.
-->
<!-- Verifies: FR-APP-16, FR-UI-02 -->
<Story
	name="Promotion chooser"
	args={{ fen: PROMOTION.fen, dests: PROMOTION.dests }}
	{template}
	play={async ({ args, canvasElement }) => {
		const chooser = await promote(canvasElement, 'e7', '{ArrowUp}');
		await expectChoicesOn(canvasElement, chooser, ['e8', 'e7', 'e6', 'e5']);
		// It takes the focus; the move waits for a choice.
		await expect(within(chooser).getByRole('button', { name: 'Queen' })).toHaveFocus();
		await expect(args.onmove).not.toHaveBeenCalled();
	}}
/>

<!-- Verifies: FR-APP-16, FR-UI-02 -->
<Story
	name="Promotion chooser, on the a-file"
	args={{ fen: PROMOTION_CAPTURE.fen, dests: PROMOTION_CAPTURE.dests }}
	{template}
	play={async ({ canvasElement }) => {
		const chooser = await promote(canvasElement, 'b7', '{ArrowUp}{ArrowLeft}');
		await expectChoicesOn(canvasElement, chooser, ['a8', 'a7', 'a6', 'a5']);
	}}
/>

<!-- Verifies: FR-APP-16, FR-UI-02 -->
<Story
	name="Promotion chooser, on the h-file"
	args={{ fen: PROMOTION_CAPTURE.fen, dests: PROMOTION_CAPTURE.dests }}
	{template}
	play={async ({ canvasElement }) => {
		const chooser = await promote(canvasElement, 'g7', '{ArrowUp}{ArrowRight}');
		await expectChoicesOn(canvasElement, chooser, ['h8', 'h7', 'h6', 'h5']);
	}}
/>

<!-- White's pawn promotes at the bottom of a flipped board, so the choices run upwards. -->
<!-- Verifies: FR-APP-16, FR-UI-02 -->
<Story
	name="Promotion chooser, flipped"
	args={{ fen: PROMOTION.fen, dests: PROMOTION.dests, orientation: 'b' }}
	{template}
	play={async ({ canvasElement }) => {
		const chooser = await promote(canvasElement, 'e7', '{ArrowDown}');
		await expectChoicesOn(canvasElement, chooser, ['e8', 'e7', 'e6', 'e5']);
	}}
/>

<!-- Verifies: FR-APP-16, FR-UI-02 -->
<Story
	name="Promotion chooser, black"
	args={{ fen: BLACK_PROMOTION.fen, dests: BLACK_PROMOTION.dests }}
	{template}
	play={async ({ canvasElement }) => {
		const chooser = await promote(canvasElement, 'c2', '{ArrowDown}');
		await expectChoicesOn(canvasElement, chooser, ['c1', 'c2', 'c3', 'c4']);
		// The arrows follow the screen: up from the queen is the knight.
		await userEvent.keyboard('{ArrowUp}');
		await expect(within(chooser).getByRole('button', { name: 'Knight' })).toHaveFocus();
	}}
/>

<!-- Verifies: FR-APP-16, FR-ACC-02 -->
<Story
	name="Promotion chosen from the keyboard"
	args={{ fen: PROMOTION.fen, dests: PROMOTION.dests }}
	{template}
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		const chooser = await promote(canvasElement, 'e7', '{ArrowUp}');
		const choice = (name: string) => within(chooser).getByRole('button', { name });
		// The arrows and Tab go round the choices and never leave them.
		await userEvent.keyboard('{ArrowUp}');
		await expect(choice('Bishop')).toHaveFocus();
		await userEvent.tab();
		await expect(choice('Queen')).toHaveFocus();
		await userEvent.tab({ shift: true });
		await expect(choice('Bishop')).toHaveFocus();
		await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}');
		await waitFor(() => expect(args.onmove).toHaveBeenCalledWith('e7', 'e8', 'n'));
		await expect(args.onmove).toHaveBeenCalledOnce();
		await expect(canvas.queryByRole('dialog')).not.toBeInTheDocument();
		await expect(canvas.getByRole('gridcell', { name: /^e8\b/ })).toHaveFocus();
	}}
/>

<!-- Escape, or a press anywhere else, puts the pawn back. -->
<!-- Verifies: FR-APP-16, FR-ACC-02 -->
<Story
	name="Promotion cancelled"
	args={{ fen: PROMOTION.fen, dests: PROMOTION.dests }}
	{template}
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await promote(canvasElement, 'e7', '{ArrowUp}');
		await userEvent.keyboard('{Escape}');
		await expect(canvas.queryByRole('dialog')).not.toBeInTheDocument();
		await announced(canvasElement, 'Promotion cancelled.');
		await expect(canvas.getByRole('gridcell', { name: /^e8\b/ })).toHaveFocus();

		await promote(canvasElement, 'e7', '{ArrowUp}');
		await userEvent.click(canvasElement.querySelector('cg-board')!);
		await expect(canvas.queryByRole('dialog')).not.toBeInTheDocument();
		await expect(canvas.getByRole('gridcell', { name: 'e7, white pawn' })).toBeInTheDocument();
		await expect(args.onmove).not.toHaveBeenCalled();
	}}
/>

<!-- A new position cancels the promotion, and coming back to the old one does not reopen it. -->
<Story
	name="Promotion dropped by a new position"
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await promote(canvasElement, 'e7', '{ArrowUp}');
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

<!-- A press outside the board only cancels: the button under it does nothing. -->
<!-- Verifies: FR-APP-16 -->
<Story
	name="Promotion cancelled outside the board"
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await promote(canvasElement, 'e7', '{ArrowUp}');
		await userEvent.click(canvas.getByRole('button', { name: 'Next position' }));
		await expect(canvas.queryByRole('dialog')).not.toBeInTheDocument();
		await expect(canvas.getByRole('gridcell', { name: 'e7, white pawn' })).toBeInTheDocument();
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

<!-- Verifies: FR-APP-16, FR-ANA-06. A knight's arrow turns a corner, as the knight does. The best move's arrow has a
     colour of its own, and the size of the others. -->
<Story
	name="With arrows"
	args={{
		fen: OPEN_GAME.fen,
		dests: OPEN_GAME.dests,
		lastMove: OPEN_GAME.lastMove,
		shapes: [
			{ orig: 'b8', dest: 'c6', brush: 'best' },
			{ orig: 'g8', dest: 'f6', brush: 'other' },
			{ orig: 'd7', dest: 'd5', brush: 'other' },
			{ orig: 'd1', dest: 'h5', brush: 'threat' },
			{ orig: 'e4', brush: 'red' }
		]
	}}
	{template}
	play={async ({ canvasElement }) => {
		const turns = (move: string) =>
			canvasElement.querySelector(`[data-move="${move}"] path`)!.getAttribute('d')!.includes('Q');
		await expect(canvasElement.querySelectorAll('[data-slot="board-arrow"]')).toHaveLength(4);
		await expect(canvasElement.querySelectorAll('[data-slot="board-circle"]')).toHaveLength(1);
		await expect(['b8c6', 'g8f6', 'd7d5', 'd1h5'].map(turns)).toEqual([true, true, false, false]);
		const lines = Array.from(canvasElement.querySelectorAll('[data-slot="board-arrow"]'), (arrow) => ({
			colour: getComputedStyle(arrow).stroke,
			width: arrow.querySelector('path')!.getAttribute('stroke-width')
		}));
		await expect(new Set(lines.map(({ width }) => width)).size).toBe(1);
		const [best, other, another, threat] = lines.map(({ colour }) => colour);
		await expect(other).toBe(another);
		await expect(new Set([best, other, threat]).size).toBe(3);
	}}
/>

<!-- Verifies: FR-APP-16 -->
<Story
	name="Drawn by the player"
	tags={['pointer']}
	args={{ fen: OPEN_GAME.fen, dests: OPEN_GAME.dests, lastMove: OPEN_GAME.lastMove }}
	{template}
	play={async ({ canvasElement }) => {
		const board = canvasElement.querySelector('cg-board')!;
		const full = Number(getComputedStyle(board).getPropertyValue('--board-arrow-opacity'));
		const arrows = () =>
			Array.from(canvasElement.querySelectorAll('[data-slot="board-arrow"]'), (arrow) => [
				arrow.getAttribute('data-move'),
				Number(getComputedStyle(arrow).opacity)
			]);
		const at = (square: string) => {
			const box = canvasElement.querySelector(`[data-square="${square}"]`)!.getBoundingClientRect();
			return { clientX: box.x + box.width / 2, clientY: box.y + box.height / 2, button: 2, buttons: 2 };
		};
		const drag = async (from: string, to: string, shown: [string, number][]) => {
			await fireEvent.mouseDown(board, at(from));
			await fireEvent.mouseMove(document, at(to));
			await waitFor(() => expect(arrows()).toEqual(shown));
			await fireEvent.mouseUp(document, at(to));
		};

		// The arrow is there while the button is still down.
		await drag('b8', 'c6', [['b8c6', full]]);
		await waitFor(() => expect(arrows()).toEqual([['b8c6', full]]));
		await drag('d7', 'd5', [
			['b8c6', full],
			['d7d5', full]
		]);
		// The same one again takes it away, and fades before it goes.
		await drag('b8', 'c6', [
			['b8c6', full / 2],
			['d7d5', full]
		]);
		await waitFor(() => expect(arrows()).toEqual([['d7d5', full]]));
		// A move takes them all away.
		within(canvasElement).getByRole('gridcell', { name: /^d7\b/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowDown}{Enter}');
		await waitFor(() => expect(arrows()).toEqual([]));
		await drag('g8', 'f6', [['g8f6', full]]);
	}}
/>
