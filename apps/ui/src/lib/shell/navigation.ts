/** The app's screens, and which form the navigation takes in a window (FR-APP-01). */

export interface Destination {
	id: 'today' | 'review' | 'train' | 'analyze' | 'settings';
	label: string;
	href: '/' | '/review' | '/train' | '/analyze' | '/settings';
	/** See `actions/keys.ts`. */
	shortcut: string;
}

/** In the order in which they are shown. The first four are the primary ones. */
export const destinations: readonly Destination[] = [
	{ id: 'today', label: 'Today', href: '/', shortcut: 'Mod+1' },
	{ id: 'review', label: 'Review', href: '/review', shortcut: 'Mod+2' },
	{ id: 'train', label: 'Train', href: '/train', shortcut: 'Mod+3' },
	{ id: 'analyze', label: 'Analyze', href: '/analyze', shortcut: 'Mod+4' },
	{ id: 'settings', label: 'Settings', href: '/settings', shortcut: 'Mod+,' }
];

/** The destination whose screen the path belongs to. */
export function destinationOf(path: string): Destination | undefined {
	return destinations.find(({ href }) => path === href || (href !== '/' && path.startsWith(`${href}/`)));
}

export type NavigationForm = 'bar' | 'rail' | 'sidebar';

/** Sizes in px that grow with the text size. */
export interface NavigationSizes {
	/** The text size's unit, normally 16. Margins and gaps grow with it. */
	rem: number;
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
	// Beside the sidebar the board can even be bigger, because a narrower screen has smaller margins.
	return boardSize(width - sizes.sidebar, height, sizes) >= boardSize(width - sizes.rail, height, sizes)
		? 'sidebar'
		: 'rail';
}

/** The board that `BoardScreen.svelte` draws in a box at least 480 px tall. Keep the two in step. */
export function boardSize(
	width: number,
	height: number,
	{ rem, panelMin }: Pick<NavigationSizes, 'rem' | 'panelMin'>
): number {
	const margin = rem * (width < 600 ? 1 : width >= 1600 ? 2 : 1.5);
	const gap = rem * 1.5;
	const frame = rem / 2;
	const innerWidth = width - 2 * margin;
	const innerHeight = height - 2 * margin;
	const available =
		height >= width
			? Math.min(innerWidth, innerHeight - gap - panelMin)
			: Math.min(innerHeight, innerWidth - gap - panelMin);
	return Math.floor((available - frame) / 8) * 8 + frame;
}
