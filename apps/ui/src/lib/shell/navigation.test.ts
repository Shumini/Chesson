import { describe, expect, it } from 'vitest';
import { boardSize } from '#lib/layout/board-size.ts';
import { destinationOf, destinations, navigationForm, type NavigationForm } from './navigation.ts';

// Verifies: FR-APP-01
describe('navigation', () => {
	it('has five primary destinations and Settings, in order', () => {
		expect(destinations.map(({ label }) => label)).toEqual([
			'Today',
			'History',
			'Review',
			'Train',
			'Analyze',
			'Settings'
		]);
	});

	it.each<[number, number, NavigationForm]>([
		[393, 852, 'bar'],
		[599, 900, 'bar'],
		[600, 900, 'rail'],
		[560, 400, 'bar'],
		// A phone held sideways.
		[852, 393, 'rail'],
		// The smallest window, common laptops, a tablet held upright.
		[960, 640, 'rail'],
		[1280, 820, 'rail'],
		[1440, 900, 'rail'],
		[820, 1180, 'rail'],
		// Wide enough for the sidebar beside a board that is as tall as the window.
		[1470, 860, 'sidebar'],
		[1920, 1000, 'sidebar'],
		// Beside the rail, these get the larger margins of wide screens.
		[1700, 900, 'sidebar'],
		[1728, 1000, 'sidebar'],
		[2560, 1360, 'sidebar']
	])('in a window of %i x %i is a %s', (width, height, form) => {
		expect(navigationForm(width, height, { rem: 16, rail: 64, sidebar: 224, panelMin: 320 })).toBe(form);
	});

	it('leaves the board its size beside a panel that the player made wider', () => {
		const sizes = { rem: 16, rail: 64, sidebar: 224, panelMin: 320 };
		expect(navigationForm(1470, 860, { ...sizes, chosen: 560 })).toBe('rail');
		expect(navigationForm(1700, 900, { ...sizes, chosen: 560 })).toBe('rail');
		// There is room for both.
		expect(navigationForm(1920, 1000, { ...sizes, chosen: 560 })).toBe('sidebar');
		// The panel is under the board, so its width doesn't matter.
		expect(navigationForm(1200, 1300, { ...sizes, chosen: 560 })).toBe(navigationForm(1200, 1300, sizes));
	});

	it('never makes a board with an evaluation bar smaller', () => {
		const sizes = { rem: 16, rail: 64, sidebar: 224, panelMin: 320 };
		const board = (width: number, height: number) =>
			boardSize(width, height, { rem: 16, panelMin: 320, hasBar: true });
		for (let width = 960; width <= 2560; width += 10)
			for (let height = 640; height <= 1360; height += 40)
				if (navigationForm(width, height, sizes) === 'sidebar')
					expect(board(width - 224, height)).toBeGreaterThanOrEqual(board(width - 64, height));
	});

	it('takes the larger margins of large text into account', () => {
		// The sidebar would make the board 520 px instead of 544.
		const sizes = { rem: 32, rail: 83, sidebar: 448, panelMin: 480 };
		expect(navigationForm(1660, 640, sizes)).toBe('rail');
		expect(navigationForm(1682, 640, sizes)).toBe('sidebar');
	});

	it('knows which destination a path belongs to', () => {
		expect(destinationOf('/')?.id).toBe('today');
		expect(destinationOf('/review/12')?.id).toBe('review');
		expect(destinationOf('/reviewer')).toBeUndefined();
	});
});
