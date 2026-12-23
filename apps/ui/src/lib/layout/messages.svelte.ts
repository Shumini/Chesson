/**
 * Where the messages of the app appear: in the corner at the bottom, unless the open screen has controls there. Then
 * they stand above those, because most of them come right after one of the controls was used.
 */

import type { Attachment } from 'svelte/attachments';

/** Between a message and what is under it. */
const GAP = 8;
/** What a message with two lines needs, in rem. */
const ROOM = 6;
/** How many messages the app shows at once, if there is room for them. */
const MOST = 3;

class MessagePlace {
	/** Free space under the messages in px, or `null` for the usual place. */
	above = $state<number | null>(null);
	/** How many messages there is room for. */
	most = $state(MOST);

	/** Keeps the messages off this element, which stands at the bottom of a board screen's panel. */
	keepOff: Attachment<HTMLElement> = (element) => {
		const panel = element.closest('[data-slot="board-screen-panel"]') ?? element;
		const measure = () => {
			const { top } = element.getBoundingClientRect();
			const above = window.innerHeight - top + GAP;
			// The board can lie above the panel, and a message must never cover it (FR-UI-02).
			const room = ROOM * parseFloat(getComputedStyle(document.documentElement).fontSize);
			const count = Math.floor((top - panel.getBoundingClientRect().top) / room);
			const isFree = above > GAP && count > 0;
			this.above = isFree ? above : null;
			this.most = isFree ? Math.min(count, MOST) : MOST;
		};
		// The panel can grow above the element, and the page can scroll.
		const watcher = new ResizeObserver(measure);
		for (const box of [element, panel, document.documentElement]) watcher.observe(box);
		window.addEventListener('scroll', measure, { capture: true, passive: true });
		return () => {
			watcher.disconnect();
			window.removeEventListener('scroll', measure, { capture: true });
			this.above = null;
			this.most = MOST;
		};
	};
}

export const messagePlace = new MessagePlace();
