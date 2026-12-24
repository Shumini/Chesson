import { expect } from 'storybook/test';

/** What a player clicks or taps. A separator that takes the focus is a divider to drag. */
const TARGETS = [
	'a[href]',
	'button',
	'input',
	'select',
	'textarea',
	...['button', 'checkbox', 'combobox', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'radio']
		.concat('slider', 'switch', 'tab')
		.map((role) => `[role="${role}"]`),
	'[role="separator"][tabindex]'
].join();

/** Whether taps in the middle of the element reach it, and taps this far from there on all four sides. */
function reach(element: HTMLElement, distance: number): { middle: boolean; sides: boolean } {
	const { left, top, width, height } = element.getBoundingClientRect();
	const [x, y] = [left + width / 2, top + height / 2];
	// A window that opens is still zooming in.
	const by = element.offsetWidth > 0 ? (distance * width) / element.offsetWidth : distance;
	const hits = (x: number, y: number) => {
		const hit = document.elementFromPoint(x, y);
		// Nobody can tap outside the window.
		if (hit === null) return true;
		return element.contains(hit) || hit.closest('label')?.control === element;
	};
	return {
		middle: hits(x, y),
		sides: hits(x - by, y) && hits(x + by, y) && hits(x, y - by) && hits(x, y + by)
	};
}

async function bigEnough(element: HTMLElement, least: number): Promise<boolean> {
	const drawn = element.offsetWidth >= least && element.offsetHeight >= least;
	const test = () => {
		// Where a box is drawn differs from where it is by up to a pixel.
		const { middle, sides } = reach(element, least / 2 - 1.5);
		// Something behind a window, or disabled, can't be tapped at all. What counts then is how it is drawn.
		return middle ? sides : drawn;
	};
	if (test()) return true;
	// The edge of a list may hide a part of it.
	element.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
	// Until it has drawn the page again, Chrome can answer for the place where things were.
	await new Promise(requestAnimationFrame);
	return test();
}

/**
 * The promotion chooser has one piece on each square of the board and may cover only four (FR-UI-02), so on a small
 * phone its pieces are as large as the squares, like everything a player taps on the board.
 */
function leastOf(element: HTMLElement, least: number): number {
	if (element.dataset.slot !== 'promotion-choice') return least;
	const square = element.closest('[data-slot="chessboard"]')?.querySelector<HTMLElement>('[data-square]');
	return square ? Math.min(least, square.offsetWidth, square.offsetHeight) : least;
}

/** Fails if a target on the page is smaller than 28 px, or 48 px where the main pointer is a finger (NFR-A11Y-06). */
export async function expectTargetSizes() {
	const least = matchMedia('(pointer: coarse)').matches ? 48 : 28;
	const targets = [...document.querySelectorAll<HTMLElement>(TARGETS)].filter((element) => {
		if (!element.checkVisibility({ visibilityProperty: true })) return false;
		if (element.closest('[aria-hidden="true"], .sr-only')) return false;
		// A link in running text is as tall as its line.
		return getComputedStyle(element).display !== 'inline';
	});
	const small: HTMLElement[] = [];
	// One after the other, because each may scroll the page.
	for (const element of targets) {
		const isBig = await bigEnough(element, leastOf(element, least));
		// A long list takes the rows out of the page that scrolled out of view.
		if (!isBig && element.isConnected) small.push(element);
	}
	const found = small.map((element) => {
		const name = element.getAttribute('aria-label') ?? element.textContent.trim();
		return `${element.dataset.slot ?? element.tagName} "${name}": ${element.offsetWidth} × ${element.offsetHeight}`;
	});
	await expect(found, `Targets under ${least} px`).toEqual([]);
}
