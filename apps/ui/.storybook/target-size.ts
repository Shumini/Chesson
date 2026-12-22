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

/** Whether a tap this far from the middle of the element still reaches it, for one that is drawn smaller. */
function reaches(element: HTMLElement, distance: number): boolean {
	const { left, top, width, height } = element.getBoundingClientRect();
	const [x, y] = [left + width / 2, top + height / 2];
	return [
		[x - distance, y],
		[x + distance, y],
		[x, y - distance],
		[x, y + distance]
	].every(([x, y]) => {
		const hit = document.elementFromPoint(x!, y!);
		// Nobody can tap outside the window.
		if (hit === null) return true;
		return element.contains(hit) || hit.closest('label')?.control === element;
	});
}

/** Fails if a target on the page is smaller than 28 px, or 48 px where the main pointer is a finger (NFR-A11Y-06). */
export async function expectTargetSizes() {
	const least = matchMedia('(pointer: coarse)').matches ? 48 : 28;
	const small = [...document.querySelectorAll<HTMLElement>(TARGETS)].filter((element) => {
		if (!element.checkVisibility({ visibilityProperty: true })) return false;
		if (element.closest('[aria-hidden="true"], .sr-only')) return false;
		// A link in running text is as tall as its line.
		if (getComputedStyle(element).display === 'inline') return false;
		// These sizes leave out the zoom of an opening window.
		if (element.offsetWidth >= least && element.offsetHeight >= least) return false;
		return !reaches(element, least / 2 - 1);
	});
	const found = small.map((element) => {
		const name = element.getAttribute('aria-label') ?? element.textContent.trim();
		return `${element.dataset.slot ?? element.tagName} "${name}": ${element.offsetWidth} × ${element.offsetHeight}`;
	});
	await expect(found, `Targets under ${least} px`).toEqual([]);
}
