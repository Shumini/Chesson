/**
 * The shortcuts as they are now: those of the catalogue, and the ones that the player changed (FR-APP-05).
 */

import { Choice, fieldsOf } from '#lib/choices.svelte.ts';
import { actionIds, catalogue, type ActionId } from './catalogue.ts';
import { ariaShortcut, isShortcut, keyLabels } from './keys.ts';

type Changed = Partial<Record<ActionId, string>>;

/** What was saved, as far as this version of the app has the actions. */
function read(value: unknown): Changed {
	const saved = fieldsOf<Changed>(value);
	const changed: Changed = {};
	for (const id of actionIds) {
		const shortcut = saved[id];
		if (typeof shortcut !== 'string' || !isShortcut(shortcut)) continue;
		if (!Object.values(changed).includes(shortcut)) changed[id] = shortcut;
	}
	return changed;
}

export class Shortcuts {
	#choice = new Choice('shortcuts', read);

	get #changed(): Changed {
		return this.#choice.current;
	}

	/** The shortcut of an action, if it has one. */
	of(id: ActionId): string | undefined {
		const own = this.#changed[id];
		if (own !== undefined) return own;
		const { shortcut } = catalogue[id];
		// A later version of the app may give an action the shortcut that the player gave another one.
		return shortcut !== undefined && Object.values(this.#changed).includes(shortcut) ? undefined : shortcut;
	}

	/** Its keys, as they are written on the keyboard. */
	keys(id: ActionId): string[] | undefined {
		const shortcut = this.of(id);
		return shortcut === undefined ? undefined : keyLabels(shortcut);
	}

	/** For `aria-keyshortcuts`. */
	aria(id: ActionId): string | undefined {
		const shortcut = this.of(id);
		return shortcut === undefined ? undefined : ariaShortcut(shortcut);
	}

	isChanged(id: ActionId): boolean {
		return this.#changed[id] !== undefined;
	}

	get areChanged(): boolean {
		return Object.keys(this.#changed).length > 0;
	}

	/** Gives an action a shortcut, or returns the action that has it already and changes nothing. */
	change(id: ActionId, shortcut: string): ActionId | null {
		const other = actionIds.find((other) => other !== id && this.of(other) === shortcut);
		if (other) return other;
		const { [id]: _, ...others } = this.#changed;
		this.#choice.current = shortcut === catalogue[id].shortcut ? others : { ...others, [id]: shortcut };
		return null;
	}

	/** Gives an action its first shortcut back, or returns the action that has it now and changes nothing. */
	reset(id: ActionId): ActionId | null {
		const { shortcut } = catalogue[id];
		if (shortcut !== undefined) return this.change(id, shortcut);
		const { [id]: _, ...others } = this.#changed;
		this.#choice.current = others;
		return null;
	}

	resetAll(): void {
		this.#choice.current = {};
	}
}

export const shortcuts = new Shortcuts();
