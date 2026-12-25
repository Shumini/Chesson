/** The app's screens, and which form the navigation takes in a window (FR-APP-01). */

import { boardSize, type BoardSizes } from '#lib/layout/board-size.ts';
import { m } from '#lib/paraglide/messages.js';

export interface Destination {
	id: 'today' | 'history' | 'review' | 'train' | 'analyze' | 'settings';
	label: string;
	href: '/' | '/history' | '/review' | '/train' | '/analyze' | '/settings';
	/** See `actions/keys.ts`. */
	shortcut: string;
}

/** In the order in which they are shown. The first five are the primary ones. */
export const destinations: readonly Destination[] = [
	{ id: 'today', label: m.screen_today(), href: '/', shortcut: 'Mod+1' },
	{ id: 'history', label: m.screen_history(), href: '/history', shortcut: 'Mod+2' },
	{ id: 'review', label: m.screen_review(), href: '/review', shortcut: 'Mod+3' },
	{ id: 'train', label: m.screen_train(), href: '/train', shortcut: 'Mod+4' },
	{ id: 'analyze', label: m.screen_analyze(), href: '/analyze', shortcut: 'Mod+5' },
	{ id: 'settings', label: m.screen_settings(), href: '/settings', shortcut: 'Mod+,' }
];

/** The destination whose screen the path belongs to. */
export function destinationOf(path: string): Destination | undefined {
	return destinations.find(({ href }) => path === href || (href !== '/' && path.startsWith(`${href}/`)));
}

export type NavigationForm = 'bar' | 'rail' | 'sidebar';

/** Windows narrower than this, in px, have the bottom bar. */
export const BAR_BELOW = 600;

/** Sizes in px that grow with the text size. */
export interface NavigationSizes extends BoardSizes {
	rail: number;
	sidebar: number;
}

/**
 * A bottom bar in windows under 600 px wide. Otherwise a rail, or the labelled sidebar where that costs the board
 * nothing. Short windows, such as phones held sideways, always have the rail. The navigation is the same on every screen,
 * so the board that counts is the one with an evaluation bar, which needs the most width.
 */
export function navigationForm(width: number, height: number, sizes: NavigationSizes): NavigationForm {
	if (width < BAR_BELOW) return 'bar';
	if (height < 480) return 'rail';
	const board = (navigation: number) => boardSize(width - navigation, height, { ...sizes, hasBar: true });
	// Beside the sidebar the board can even be bigger, because a narrower screen has smaller margins.
	return board(sizes.sidebar) >= board(sizes.rail) ? 'sidebar' : 'rail';
}
