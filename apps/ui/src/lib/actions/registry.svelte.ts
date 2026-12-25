/** The actions that the open screen offers now, and what they do (FR-APP-04). */

import { SvelteMap } from 'svelte/reactivity';
import { actionIds, catalogue, type ActionId } from './catalogue.ts';
import { matches, whereOf } from './keys.ts';
import { shortcuts } from './shortcuts.svelte.ts';

export interface Handler {
	run: () => void;
	/** Whether it can't be done now, such as taking back a move before the first one. */
	disabled?: () => boolean;
}

export type Handlers = Partial<Record<ActionId, Handler>>;

export class ActionRegistry {
	#handlers = new SvelteMap<ActionId, Handler>();

	/** The ids on offer, in the order of the catalogue. */
	readonly available = $derived(actionIds.filter((id) => this.#handlers.has(id)));

	/** Offers actions until the returned function is called. */
	add(handlers: Handlers): () => void {
		const entries = Object.entries(handlers) as [ActionId, Handler][];
		for (const [id, handler] of entries) this.#handlers.set(id, handler);
		return () => {
			// The next screen may have its own by now.
			for (const [id, handler] of entries) {
				if (this.#handlers.get(id) === handler) this.#handlers.delete(id);
			}
		};
	}

	/** Whether the action can be done now. */
	enabled(id: ActionId): boolean {
		const handler = this.#handlers.get(id);
		return handler !== undefined && !handler.disabled?.();
	}

	run(id: ActionId): void {
		if (this.enabled(id)) this.#handlers.get(id)!.run();
	}

	/** Runs the action whose shortcut was pressed, if any. */
	onKeydown(event: KeyboardEvent): void {
		if (event.defaultPrevented || event.isComposing) return;
		const id = this.available.find((id) => {
			const shortcut = shortcuts.of(id);
			return shortcut !== undefined && matches(event, shortcut) && worksAt(shortcut, event.target);
		});
		if (!id) return;
		// Also when it can't be done now, so that the key never does something else of the browser's.
		event.preventDefault();
		if (!event.repeat || catalogue[id].repeats) this.run(id);
	}
}

/** Whether the shortcut works while this element has the focus. */
function worksAt(shortcut: string, target: EventTarget | null): boolean {
	const where = whereOf(shortcut);
	if (!(target instanceof Element)) return where !== 'board';
	// A window or a menu on top keeps the keys to itself.
	if (target.closest('dialog, [role="dialog"], [role="menu"], [role="listbox"]')) return false;
	const isText = target.closest('input, textarea, [contenteditable]') !== null;
	switch (where) {
		case 'board':
			return !isText && target.closest('[data-slot="chessboard"], [data-board-keys]') !== null;
		case 'outsideText':
			return !isText;
		case 'everywhere':
			return true;
	}
}

export const actions = new ActionRegistry();

/** Offers the actions of a component for as long as it is on the page. Call it while the component is set up. */
export function offerActions(handlers: Handlers): void {
	$effect(() => actions.add(handlers));
}
