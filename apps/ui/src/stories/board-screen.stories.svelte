<!-- The board screen layout (C-9, NFR-USE-06) in the reference windows of the art direction's layout rules.
     Each story draws the screen in a box of that window's size, because the layout follows its own box. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fireEvent, userEvent, waitFor, within } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { START } from './chessboard-positions.ts';

	interface Window {
		width: number;
		height: number;
		/** Move pairs in the panel's list, as on the analysis board. */
		moves?: number;
	}

	const { Story } = defineMeta({
		title: 'Layout/Board screen',
		parameters: { layout: 'fullscreen' }
	});

	/** Measures the board cell, the playing surface and the panel of the screen in `canvasElement`. */
	function measure(canvasElement: HTMLElement) {
		const box = (selector: string) => canvasElement.querySelector(selector)!.getBoundingClientRect();
		const screen = box('[data-slot="board-screen"]');
		const board = box('[data-slot="board-screen-board"]');
		const panel = box('[data-slot="board-screen-panel"]');
		return {
			board: board.width,
			square: board.height === board.width,
			surface: box('cg-container').width,
			panel: panel.width,
			panelHeight: panel.height,
			left: board.left - screen.left,
			top: board.top - screen.top,
			beside: panel.left >= board.right
		};
	}

	/** Waits for chessground to size itself, then checks the layout against the window rules. */
	async function expectLayout(canvasElement: HTMLElement, expected: Partial<ReturnType<typeof measure>>) {
		await waitFor(() => expect(canvasElement.querySelectorAll('cg-board piece')).toHaveLength(32));
		await waitFor(() => {
			const { board, surface } = measure(canvasElement);
			return expect(board - surface).toBe(8);
		});
		const layout = measure(canvasElement);
		await expect(layout).toMatchObject(expected);
		await expect(layout.square).toBe(true);
		// The playing surface is a multiple of 8 px, so every square is a whole pixel.
		await expect(layout.surface % 8).toBe(0);
	}
</script>

{#snippet screen(args: Window)}
	<div style:width="{args.width}px" style:height="{args.height}px" class="bg-background">
		<BoardScreen panelLabel="Game">
			{#snippet board()}
				<Chessboard fen={START.fen} viewOnly />
			{/snippet}
			{#snippet panel()}
				<!-- The analysis board's panel: the move list scrolls inside the card, which never shrinks below
				     its fixed parts and three rows of moves. -->
				<Card.Root size="sm" class="min-h-min flex-1">
					<Card.Header>
						<Card.Title>Analysis board</Card.Title>
						<Card.Description>The panel: 320 to 560 px beside the board.</Card.Description>
					</Card.Header>
					<Card.Content class="min-h-min flex-1">
						<ScrollArea class="min-h-moves flex-1 contain-size" viewportLabel="Moves">
							<ol class="grid gap-y-1 text-sm tabular-nums">
								{#each Array.from({ length: args.moves ?? 0 }, (_, i) => i + 1) as n (n)}
									<li>{n}. e4 e5</li>
								{/each}
							</ol>
						</ScrollArea>
					</Card.Content>
					<Card.Footer>
						<Button variant="outline">Flip</Button>
					</Card.Footer>
				</Card.Root>
			{/snippet}
		</BoardScreen>
	</div>
{/snippet}

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Smallest window"
	args={{ width: 960, height: 640 }}
	template={screen}
	play={async ({ canvasElement }) => {
		// The height limits the board; the panel keeps its 320 px minimum.
		await expectLayout(canvasElement, { board: 568, surface: 560, panel: 320, beside: true, top: 36 });
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Full HD laptop at 150 percent"
	args={{ width: 1280, height: 640 }}
	template={screen}
	play={async ({ canvasElement }) => {
		// The panel stops at 560 px; the rest of the width goes to the margins.
		await expectLayout(canvasElement, { board: 592, panel: 560, beside: true, top: 24, left: 52 });
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="MacBook Air 13-inch"
	args={{ width: 1470, height: 920 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 872, surface: 864, beside: true });
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Large monitor"
	args={{ width: 2560, height: 1360 }}
	template={screen}
	play={async ({ canvasElement }) => {
		// 32 px margins from 1600 px wide.
		await expectLayout(canvasElement, { board: 1296, panel: 560, beside: true, top: 32 });
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Tablet in portrait"
	args={{ width: 820, height: 1180 }}
	template={screen}
	play={async ({ canvasElement }) => {
		// Portrait windows put the board on top and the panel under it.
		await expectLayout(canvasElement, { board: 768, beside: false, top: 24 });
		await expect(measure(canvasElement).panelHeight).toBeGreaterThanOrEqual(320);
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Phone held sideways"
	args={{ width: 852, height: 393 }}
	template={screen}
	play={async ({ canvasElement }) => {
		// Short windows: 16 px margins and a panel of at least 240 px beside the board.
		await expectLayout(canvasElement, { board: 360, beside: true, left: 16 });
		await expect(measure(canvasElement).panel).toBeGreaterThanOrEqual(240);
	}}
/>

<!-- A long game: the move list scrolls inside the panel, and the panel stays as tall as the board. -->
<!-- Verifies: NFR-USE-06 -->
<Story
	name="Long game in the smallest window"
	args={{ width: 960, height: 640, moves: 60 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 568, panelHeight: 568 });
		const viewport = canvasElement.querySelector<HTMLElement>('[data-slot="scroll-area-viewport"]')!;
		await expect(viewport.scrollHeight).toBeGreaterThan(viewport.clientHeight);
		const footer = canvasElement.querySelector('[data-slot="card-footer"]')!.getBoundingClientRect();
		const screen = canvasElement.querySelector('[data-slot="board-screen"]')!.getBoundingClientRect();
		await expect(footer.bottom).toBeLessThanOrEqual(screen.bottom);
	}}
/>

<!-- A short window: the panel keeps three rows of moves and its footer, and the screen scrolls. -->
<!-- Verifies: NFR-USE-06 -->
<Story
	name="Long game in a phone held sideways"
	args={{ width: 852, height: 393, moves: 60 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 360, beside: true });
		const viewport = canvasElement.querySelector<HTMLElement>('[data-slot="scroll-area-viewport"]')!;
		await expect(viewport.clientHeight).toBeGreaterThanOrEqual(72);
		const content = viewport.closest('[data-slot="card-content"]')!.getBoundingClientRect();
		const footer = canvasElement.querySelector('[data-slot="card-footer"]')!.getBoundingClientRect();
		await expect(footer.top).toBeGreaterThanOrEqual(content.bottom);
	}}
/>

<!-- Verifies: FR-APP-11 -->
<Story
	name="Dragged divider"
	tags={['pointer']}
	args={{ width: 1280, height: 820 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 768, panel: 440 });
		const divider = within(canvasElement).getByRole('separator');
		const centre = () => {
			const { left, width } = divider.getBoundingClientRect();
			return left + width / 2;
		};
		// The pointer capture needs a real pointer, which a test has not.
		divider.setPointerCapture = () => {};
		const pointer = (type: 'pointerDown' | 'pointerMove' | 'pointerUp', clientX: number) =>
			fireEvent[type](divider, { clientX, pointerId: 1, button: 0 });

		// A click changes nothing.
		await pointer('pointerDown', centre());
		await pointer('pointerUp', centre());
		await expect(remembered.panel).toBeNull();

		const start = centre();
		await pointer('pointerDown', start);
		await pointer('pointerMove', start - 60);
		await waitFor(() => expect(Math.abs(centre() - (start - 60))).toBeLessThanOrEqual(4));
		// As far as it goes: the panel has its largest width.
		await pointer('pointerMove', 0);
		await waitFor(() => expect(measure(canvasElement).panel).toBe(560));
		await pointer('pointerMove', start - 60);
		await pointer('pointerUp', start - 60);
		const { panel, board } = measure(canvasElement);
		await expect(remembered.panel).toBe(panel);
		await expectLayout(canvasElement, { board, panel, beside: true });
		await expect(board).toBeLessThan(768);

		// Double-clicking makes the board as big as it can be again.
		await userEvent.dblClick(divider);
		await waitFor(() => expect(measure(canvasElement).board).toBe(768));
		await expect(remembered.panel).toBeNull();
	}}
/>

<!-- Verifies: FR-APP-11, NFR-A11Y-02 -->
<Story
	name="Divider by keyboard"
	tags={['pointer']}
	args={{ width: 1280, height: 820 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 768, panel: 440 });
		const divider = within(canvasElement).getByRole('separator', { name: 'Divider between board and panel' });
		const press = async (keys: string, panel: number) => {
			await userEvent.keyboard(keys);
			await waitFor(() => expect(measure(canvasElement).panel).toBe(panel));
			await waitFor(() => expect(divider).toHaveAttribute('aria-valuenow', String(panel)));
		};
		divider.focus();
		await press('{ArrowLeft}', 456);
		await press('{ArrowLeft}', 472);
		await press('{ArrowRight}', 456);
		await press('{Home}', 560);
		await press('{ArrowLeft}', 560);
		await press('{End}', 320);
		await press('{Enter}', 440);
		await press('{ArrowLeft}', 456);
	}}
/>

<!-- The panel is on the left where the text runs from right to left, so the divider works the other way. The board
     itself doesn't change. -->
<!-- Verifies: NFR-I18N-04, FR-APP-11 -->
<Story
	name="Divider with text from right to left"
	tags={['pointer']}
	globals={{ direction: 'rtl' }}
	args={{ width: 1280, height: 820 }}
	template={screen}
	play={async ({ canvasElement }) => {
		await expectLayout(canvasElement, { board: 768, panel: 440, beside: false });
		const square = (name: string) =>
			canvasElement.querySelector(`[data-square="${name}"]`)!.getBoundingClientRect();
		await expect(square('a1').left).toBeLessThan(square('h1').left);

		const divider = within(canvasElement).getByRole('separator');
		const centre = () => {
			const { left, width } = divider.getBoundingClientRect();
			return left + width / 2;
		};
		divider.setPointerCapture = () => {};
		const start = centre();
		await fireEvent.pointerDown(divider, { clientX: start, pointerId: 1, button: 0 });
		await fireEvent.pointerMove(divider, { clientX: start + 60, pointerId: 1 });
		await waitFor(() => expect(Math.abs(centre() - (start + 60))).toBeLessThanOrEqual(4));
		await fireEvent.pointerUp(divider, { clientX: start + 60, pointerId: 1 });
		await expect(remembered.panel).toBeGreaterThan(440);

		// The arrow keys move the divider to where they point.
		divider.focus();
		const press = async (keys: string, panel: number) => {
			await userEvent.keyboard(keys);
			await waitFor(() => expect(divider).toHaveAttribute('aria-valuenow', String(panel)));
		};
		await press('{Enter}', 440);
		await press('{ArrowRight}', 456);
		await press('{ArrowLeft}', 440);
	}}
/>

<!-- The board stays playable in the smallest window, whatever was chosen in a bigger one. -->
<!-- Verifies: FR-APP-11 -->
<Story
	name="Remembered divider in the smallest window"
	args={{ width: 960, height: 640 }}
	template={screen}
	play={async ({ canvasElement }) => {
		remembered.panel = 500;
		await waitFor(() => expect(measure(canvasElement).panel).toBe(500));
		await expectLayout(canvasElement, { board: 384, beside: true });
	}}
/>

<!-- Verifies: FR-APP-11 -->
<Story
	name="Remembered divider in portrait"
	args={{ width: 820, height: 1180 }}
	template={screen}
	play={async ({ canvasElement }) => {
		remembered.panel = 500;
		await expectLayout(canvasElement, { board: 768, beside: false, top: 24 });
		await expect(within(canvasElement).queryByRole('separator')).toBeNull();
	}}
/>
