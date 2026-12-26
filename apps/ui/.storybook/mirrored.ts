import { expect } from 'storybook/test';
import { tick } from 'svelte';
import { direction } from './direction.svelte.ts';

interface Box {
	left: number;
	right: number;
	top: number;
	bottom: number;
}

/**
 * Whether it keeps its direction in every language: the board, moves in notation, names, and messages, which take the
 * direction once for all. Bits UI writes the page's own direction on some of its elements.
 */
function isFixed(element: Element): boolean {
	const own = element.parentElement?.closest('[dir]:not(html)')?.getAttribute('dir');
	return own !== undefined && own !== direction.current;
}

/** Everything the story draws, except words in a line, which follow each other as their own language wants. */
function drawn(): Element[] {
	return [...document.querySelectorAll('body *')].filter((element) => {
		if (isFixed(element) || element.closest('svg') !== (element.matches('svg') ? element : null)) {
			return false;
		}
		if (!element.checkVisibility({ visibilityProperty: true })) return false;
		// They draw nothing, and WebKit always gives their places from left to right. The cells are compared.
		if (element.matches('colgroup, col')) return false;
		// Words for screen readers only.
		if (element.clientWidth <= 1 && getComputedStyle(element).position === 'absolute') return false;
		const parent = element.parentElement!;
		const laidOut = /flex|grid/.test(getComputedStyle(parent).display);
		return laidOut || !isInline(element);
	});
}

const isInline = (element: Element) => getComputedStyle(element).display.startsWith('inline');

/** Where the element is, and where the text in it is, if it holds a line of text. */
function boxesOf(element: Element): Box[] {
	const boxes = [element.getBoundingClientRect()];
	const ownDirection = element.hasAttribute('dir');
	if (!ownDirection && element.textContent.trim() !== '' && [...element.children].every(isInline)) {
		const range = document.createRange();
		range.selectNodeContents(element);
		boxes.push(range.getBoundingClientRect());
	}
	return boxes.map(({ left, right, top, bottom }) => ({ left, right, top, bottom }));
}

/** How far it is from where a mirror as wide as the window shows it. */
const distance = (box: Box, mirrored: Box, width: number): number =>
	Math.max(
		Math.abs(width - mirrored.right - box.left),
		Math.abs(width - mirrored.left - box.right),
		Math.abs(mirrored.top - box.top),
		Math.abs(mirrored.bottom - box.bottom)
	);

/** Waits until nothing on the page has moved for a while: sizes that scripts measure, menus that open. */
async function settled() {
	// The first story asks for the font when it is drawn. Until it is there, the words are as wide as in another font.
	await document.fonts.ready;
	// Boxes that scroll start where their content does, whichever way that is.
	for (const element of document.querySelectorAll('body *')) {
		if (element.scrollTop !== 0 || element.scrollLeft !== 0) element.scrollTo(0, 0);
	}
	let last = '';
	for (let same = 0, frame = 0; same < 3 && frame < 120; frame += 1) {
		await new Promise(requestAnimationFrame);
		for (const animation of document.getAnimations()) {
			if (Number.isFinite(animation.effect?.getComputedTiming().endTime)) animation.finish();
		}
		const now = JSON.stringify(drawn().map(boxesOf));
		same = now === last ? same + 1 : 0;
		last = now;
	}
}

/**
 * Fails if the page is not the mirror image of itself when the text runs the other way (NFR-I18N-04). It turns the
 * story around where the play function left it, and compares where every box is.
 */
export async function expectMirrored() {
	// A full stop goes to the other end of its line. The letters beside it would move closer or apart, which can be
	// just enough to break a line elsewhere.
	const root = document.documentElement;
	root.style.fontKerning = 'none';
	await settled();
	const before = new Map(drawn().map((element) => [element, boxesOf(element)]));

	const own = direction.current;
	direction.current = own === 'ltr' ? 'rtl' : 'ltr';
	await tick();
	await settled();
	const width = root.clientWidth;
	const problems: string[] = [];
	for (const [element, [box, text]] of before) {
		if (!element.isConnected || isFixed(element)) continue;
		const [mirrored, mirroredText] = boxesOf(element);
		const moved = distance(box!, mirrored!, width);
		const textMoved = text && mirroredText ? distance(text, mirroredText, width) : 0;
		if (moved > 1.5 || textMoved > 3) {
			const name = element.getAttribute('data-slot') ?? element.tagName.toLowerCase();
			const words = element.textContent.trim().replace(/\s+/g, ' ').slice(0, 30);
			problems.push(`${name} "${words}" is ${Math.round(Math.max(moved, textMoved))} px off`);
		}
	}

	direction.current = own;
	root.style.fontKerning = '';
	await tick();
	await expect(problems.slice(0, 10), 'Not mirrored when the text runs the other way').toEqual([]);
}
