/** The app's screens, and which form the navigation takes in a window (FR-APP-01). */

export interface Destination {
	id: 'today' | 'review' | 'train' | 'analyze' | 'settings';
	label: string;
	href: '/' | '/review' | '/train' | '/analyze' | '/settings';
}

/** In the order in which they are shown. The first four are the primary ones, opened by Ctrl or Cmd and 1 to 4. */
export const destinations: readonly Destination[] = [
	{ id: 'today', label: 'Today', href: '/' },
	{ id: 'review', label: 'Review', href: '/review' },
	{ id: 'train', label: 'Train', href: '/train' },
	{ id: 'analyze', label: 'Analyze', href: '/analyze' },
	{ id: 'settings', label: 'Settings', href: '/settings' }
];

const PRIMARY = destinations.slice(0, 4);

/** The destination whose screen the path belongs to. */
export function destinationOf(path: string): Destination | undefined {
	return destinations.find(({ href }) => path === href || (href !== '/' && path.startsWith(`${href}/`)));
}

/** The destination that a key press opens, if any. */
export function shortcutDestination(
	event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>
): Destination | undefined {
	if (event.ctrlKey === event.metaKey || event.altKey || event.shiftKey) return undefined;
	// The key's place counts where the number row types something else, as on a French keyboard.
	const digit = /^[1-4]$/.test(event.key) ? event.key : /^Digit([1-4])$/.exec(event.code)?.[1];
	return digit ? PRIMARY[Number(digit) - 1] : undefined;
}

export type NavigationForm = 'bar' | 'rail' | 'sidebar';

/** The widths of the rail and the sidebar and the smallest panel, in px. They grow with the text size. */
export interface NavigationSizes {
	rail: number;
	sidebar: number;
	panelMin: number;
}

/**
 * A bottom bar in windows under 600 px wide. Otherwise a rail, or the labelled sidebar where that costs the board
 * nothing. Short windows, such as phones held sideways, always have the rail.
 */
export function navigationForm(width: number, height: number, sizes: NavigationSizes): NavigationForm {
	if (width < 600) return 'bar';
	if (height < 480) return 'rail';
	const withSidebar = boardSize(width - sizes.sidebar, height, sizes.panelMin);
	return withSidebar === boardSize(width - sizes.rail, height, sizes.panelMin) ? 'sidebar' : 'rail';
}

/** The board that `BoardScreen.svelte` draws in a box at least 480 px tall. Keep the two in step. */
export function boardSize(width: number, height: number, panelMin: number): number {
	const margin = width < 600 ? 16 : width >= 1600 ? 32 : 24;
	const gap = 24;
	const frame = 8;
	const innerWidth = width - 2 * margin;
	const innerHeight = height - 2 * margin;
	const available =
		height >= width
			? Math.min(innerWidth, innerHeight - gap - panelMin)
			: Math.min(innerHeight, innerWidth - gap - panelMin);
	return Math.floor((available - frame) / 8) * 8 + frame;
}
