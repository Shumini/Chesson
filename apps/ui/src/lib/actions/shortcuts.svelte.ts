/**
 * The shortcuts as they are now: those of the catalogue, and the ones that the player changed (FR-APP-05). They belong
 * to this computer's keyboard, so the webview keeps them, like the text size (`design/appearance.svelte.ts`).
 */

import { m } from '#lib/paraglide/messages.js';
import { actionIds, catalogue, GROUPS, type ActionId, type Group } from './catalogue.ts';
import { ariaShortcut, isShortcut, keyLabels, whereOf } from './keys.ts';

type Changed = Partial<Record<ActionId, string>>;

export interface ActionGroup {
	id: Group | 'onBoard';
	name: string;
	/** In the order in which they are shown. */
	actions: ActionId[];
}

const KEY = 'chesson.shortcuts';

/** What was saved, as far as this version of the app has the actions. */
function read(): Changed {
	let saved: Record<string, unknown>;
	try {
		saved = Object(JSON.parse(localStorage.getItem(KEY) ?? '{}')) as typeof saved;
	} catch {
		return {};
	}
	const changed: Changed = {};
	for (const id of actionIds) {
		const shortcut = saved[id];
		if (typeof shortcut !== 'string' || !isShortcut(shortcut)) continue;
		if (!Object.values(changed).includes(shortcut)) changed[id] = shortcut;
	}
	return changed;
}

export class Shortcuts {
	#changed = $state.raw(read());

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

	/** All actions by group. The last group has those whose keys work only while the board has the focus. */
	get groups(): ActionGroup[] {
		const isOnBoard = (id: ActionId) => {
			const shortcut = this.of(id);
			return shortcut !== undefined && whereOf(shortcut) === 'board';
		};
		const groups = [...new Set(actionIds.map((id) => catalogue[id].group))];
		return [
			...groups.map((group) => ({
				id: group,
				name: GROUPS[group],
				actions: actionIds.filter((id) => catalogue[id].group === group && !isOnBoard(id))
			})),
			{ id: 'onBoard', name: m.action_group_on_board(), actions: actionIds.filter(isOnBoard) }
		];
	}

	/** Gives an action a shortcut, or returns the action that has it already and changes nothing. */
	change(id: ActionId, shortcut: string): ActionId | null {
		const other = actionIds.find((other) => other !== id && this.of(other) === shortcut);
		if (other) return other;
		const { [id]: _, ...others } = this.#changed;
		this.#save(shortcut === catalogue[id].shortcut ? others : { ...others, [id]: shortcut });
		return null;
	}

	/** Gives an action its first shortcut back, or returns the action that has it now and changes nothing. */
	reset(id: ActionId): ActionId | null {
		const { shortcut } = catalogue[id];
		if (shortcut !== undefined) return this.change(id, shortcut);
		const { [id]: _, ...others } = this.#changed;
		this.#save(others);
		return null;
	}

	resetAll(): void {
		this.#save({});
	}

	#save(changed: Changed): void {
		this.#changed = changed;
		localStorage.setItem(KEY, JSON.stringify(changed));
	}
}

export const shortcuts = new Shortcuts();
