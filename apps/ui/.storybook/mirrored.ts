import { expect } from 'storybook/test';
import { tick } from 'svelte';
import { direction } from './direction.svelte.ts';

interface Box {
	left: number;
	right: number;
	top: number;
	bottom: number;
}

/** What has a direction of its own: the board, moves in notation, and messages, which take it once for all. */
const FIXED = '[dir]:not(html) *';

/** Everything the story draws, except words in a line, which follow each other as their own language wants. */
function drawn(): Element[] {
	return [...document.querySelectorAll('body *')].filter((element) => {
		if (element.matches(FIXED) || element.closest('svg') !== (element.matches('svg') ? element : null)) {
			return false;
		}
		if (!element.checkVisibility({ visibilityProperty: true })) return false;
		// Words for screen readers only.
		if (element.clientWidth <= 1 && getComputedStyle(element).position === 'absolute') return false;
		const parent = element.parentElement!;
		const laidOut = /flex|grid/.test(getComputedStyle(parent).display);
		return laidOut || !getComputedStyle(element).display.startsWith('inline');
	});
}

const boxOf = (element: Element): Box => {
	const { left, right, top, bottom } = element.getBoundingClientRect();
	return { left, right, top, bottom };
};

/** Waits until nothing on the page has moved for a while: sizes that scripts measure, menus that open. */
async function settled() {
	let last = '';
	for (let same = 0, frame = 0; same < 3 && frame < 120; frame += 1) {
		await new Promise(requestAnimationFrame);
		for (const animation of document.getAnimations()) {
			if (Number.isFinite(animation.effect?.getComputedTiming().endTime)) animation.finish();
		}
		const now = JSON.stringify(drawn().map(boxOf));
		same = now === last ? same + 1 : 0;
		last = now;
	}
}

/**
 * Fails if the page is not the mirror image of itself when the text runs the other way (NFR-I18N-04). It turns the
 * story around where the play function left it, and compares where every box is.
 */
export async function expectMirrored() {
	await settled();
	const before = new Map(drawn().map((element) => [element, boxOf(element)]));

	const own = direction.current;
	direction.current = own === 'ltr' ? 'rtl' : 'ltr';
	await tick();
	await settled();
	const width = document.documentElement.clientWidth;
	const problems: string[] = [];
	for (const [element, box] of before) {
		if (!element.isConnected) continue;
		const now = boxOf(element);
		const moved = Math.max(
			Math.abs(width - now.right - box.left),
			Math.abs(width - now.left - box.right),
			Math.abs(now.top - box.top),
			Math.abs(now.bottom - box.bottom)
		);
		if (moved > 1.5) {
			const name = element.getAttribute('data-slot') ?? element.tagName.toLowerCase();
			const text = element.textContent.trim().replace(/\s+/g, ' ').slice(0, 30);
			problems.push(`${name} "${text}" is ${Math.round(moved)} px off`);
		}
	}

	direction.current = own;
	await tick();
	await expect(problems.slice(0, 10), 'Not mirrored when the text runs the other way').toEqual([]);
}
