import { describe, expect, it } from 'vitest';
import { boardSize, panelWidthAt } from './board-size.ts';

// The same windows as in board-screen.stories.svelte, which measures what the stylesheet makes of them.
// Verifies: C-9
it.each([
	[960, 640, 320, 568],
	[1280, 640, 320, 592],
	[1470, 920, 320, 872],
	[2560, 1360, 320, 1296],
	[820, 1180, 320, 768],
	[852, 393, 240, 360]
])('in a box of %i x %i with a panel of %i px the board is %i px', (width, height, panelMin, board) => {
	expect(boardSize(width, height, { rem: 16, panelMin })).toBe(board);
});

// Verifies: C-9
it.each([
	['beside the board', 960, 640, 320, 536],
	// The height decides, so the bar takes from the margin.
	['beside the board', 1470, 920, 320, 872],
	['beside the board', 820, 1180, 320, 736],
	['above the board', 393, 800, 320, 360]
])('leaves room for the bar %s in a box of %i x %i', (_place, width, height, panelMin, board) => {
	expect(boardSize(width, height, { rem: 16, panelMin, hasBar: true })).toBe(board);
});

// Verifies: FR-APP-11
describe('panelWidthAt', () => {
	const limits = { min: 320, max: 560 };
	const divider = (width: number, height: number, panel: number) => {
		const board = boardSize(width, height, { rem: 16, panelMin: panel });
		return (width - board - 24 - panel) / 2 + board + 12;
	};

	it.each([
		[1280, 820],
		// The window has room to spare on both sides.
		[2560, 1000]
	])('puts the divider under the pointer in a window of %i x %i', (width, height) => {
		for (let x = divider(width, height, 560); x <= divider(width, height, 320); x += 5) {
			const panel = panelWidthAt(x, { width, height }, 16, limits);
			// The board grows in steps of 8 px.
			expect(Math.abs(divider(width, height, panel) - x)).toBeLessThanOrEqual(4);
		}
	});

	it('stops at the limits', () => {
		expect(panelWidthAt(0, { width: 1280, height: 820 }, 16, limits)).toBe(560);
		expect(panelWidthAt(1280, { width: 1280, height: 820 }, 16, limits)).toBe(320);
	});
});
