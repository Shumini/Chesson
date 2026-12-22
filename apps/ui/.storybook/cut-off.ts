import { expect } from 'storybook/test';

/**
 * Fails if something on the page can't be read: text past the window's edge, or cut off by a box that doesn't scroll
 * (NFR-A11Y-05). An ellipsis is meant, and what a scrolling box hides can be scrolled to.
 */
export async function expectNothingCutOff() {
	const problems = new Set<string>();
	for (const element of document.querySelectorAll<HTMLElement>('body *')) {
		if (!(element instanceof HTMLElement) || !element.checkVisibility({ visibilityProperty: true })) continue;
		const text = element.textContent.trim().replace(/\s+/g, ' ').slice(0, 40);
		if (text === '' || element.closest('.sr-only, [aria-hidden="true"]')) continue;

		const { overflowX, overflowY, textOverflow } = getComputedStyle(element);
		const clips = (overflow: string) => overflow === 'hidden' || overflow === 'clip';
		const wide =
			clips(overflowX) && textOverflow !== 'ellipsis' && element.scrollWidth > element.clientWidth + 1;
		const tall =
			clips(overflowY) && textOverflow !== 'ellipsis' && element.scrollHeight > element.clientHeight + 1;
		if (wide || tall) problems.add(`${element.dataset.slot ?? element.tagName} cuts off "${text}"`);

		if (element.childElementCount > 0) continue;
		let box = element.parentElement;
		while (
			box &&
			!(getComputedStyle(box).overflowX.match(/auto|scroll/) && box.scrollWidth > box.clientWidth)
		) {
			box = box.parentElement;
		}
		const { left, right } = element.getBoundingClientRect();
		if (!box && (left < -1 || right > innerWidth + 1)) problems.add(`"${text}" is past the window's edge`);

		// Nothing scrolls to what is left of where a box starts.
		let clip = element.parentElement;
		while (clip && getComputedStyle(clip).overflowX === 'visible') clip = clip.parentElement;
		if (clip && left + clip.scrollLeft < clip.getBoundingClientRect().left - 1) {
			problems.add(`"${text}" is left of its box`);
		}
	}
	await expect([...problems]).toEqual([]);
}
