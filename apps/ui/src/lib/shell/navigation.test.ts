import { describe, expect, it } from 'vitest';
import {
	destinationOf,
	destinations,
	navigationForm,
	shortcutDestination,
	type NavigationForm
} from './navigation.ts';

const press = (key: string, modifiers: Partial<KeyboardEvent> = {}) => ({
	key,
	code: '',
	ctrlKey: false,
	metaKey: false,
	altKey: false,
	shiftKey: false,
	...modifiers
});

// Verifies: FR-APP-01
describe('navigation', () => {
	it('has four primary destinations and Settings, in order', () => {
		expect(destinations.map(({ label }) => label)).toEqual([
			'Today',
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
		expect(navigationForm(width, height, { rem: 16, rail: 64, sidebar: 256, panelMin: 320 })).toBe(form);
	});

	it('takes the larger margins of large text into account', () => {
		// The sidebar would make the board 536 px instead of 544.
		const sizes = { rem: 32, rail: 83, sidebar: 512, panelMin: 480 };
		expect(navigationForm(1660, 640, sizes)).toBe('rail');
		expect(navigationForm(1682, 640, sizes)).toBe('sidebar');
	});

	it('opens the first four with Ctrl or Cmd and a number', () => {
		const open = (event: ReturnType<typeof press>) => shortcutDestination(event)?.id;
		expect(open(press('1', { ctrlKey: true }))).toBe('today');
		expect(open(press('2', { metaKey: true }))).toBe('review');
		expect(open(press('3', { ctrlKey: true }))).toBe('train');
		expect(open(press("'", { code: 'Digit4', ctrlKey: true }))).toBe('analyze');
		expect(open(press('5', { ctrlKey: true }))).toBeUndefined();
		expect(open(press('1'))).toBeUndefined();
		expect(open(press('1', { ctrlKey: true, altKey: true }))).toBeUndefined();
	});

	it('knows which destination a path belongs to', () => {
		expect(destinationOf('/')?.id).toBe('today');
		expect(destinationOf('/review/12')?.id).toBe('review');
		expect(destinationOf('/reviewer')).toBeUndefined();
	});
});
