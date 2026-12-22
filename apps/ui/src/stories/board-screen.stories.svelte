<!-- The board screen layout (C-9, NFR-USE-06) in the reference windows of the art direction's layout rules.
     Each story draws the screen in a box of that window's size, because the layout follows its own box. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, waitFor } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import * as Card from '#lib/components/ui/card/index.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { START } from './chessboard-positions.ts';

	interface Window {
		width: number;
		height: number;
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
		const layout = measure(canvasElement);
		await expect(layout).toMatchObject(expected);
		await expect(layout.square).toBe(true);
		// The playing surface is a multiple of 8 px, so every square is a whole pixel.
		await expect(layout.surface % 8).toBe(0);
		await expect(layout.board - layout.surface).toBe(8);
	}
</script>

{#snippet screen(args: Window)}
	<div style:width="{args.width}px" style:height="{args.height}px" class="bg-background">
		<BoardScreen panelLabel="Game">
			{#snippet board()}
				<Chessboard fen={START.fen} viewOnly />
			{/snippet}
			{#snippet panel()}
				<Card.Root size="sm" class="flex-1">
					<Card.Header>
						<Card.Title>Analysis board</Card.Title>
						<Card.Description>The panel: 320 to 560 px beside the board.</Card.Description>
					</Card.Header>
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
		await expectLayout(canvasElement, { board: 864, surface: 856, beside: true });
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
