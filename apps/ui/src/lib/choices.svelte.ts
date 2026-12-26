/**
 * What the player chose, and how they left the app, for the next start (FR-APP-09, FR-APP-11). The library keeps it with
 * everything else of the player (FR-DAT-09), so it is in every backup. It is there before the first screen is drawn, so
 * nothing changes before the player's eyes.
 */

import { commands, type ChoiceNameDto as ChoiceName } from '#lib/bindings.ts';

/** What the library had when the app started. */
let kept = new Map<ChoiceName, unknown>();
/** Those of the modules that are loaded by now. */
const all: { load: () => void }[] = [];

function parse(json: string): unknown {
	try {
		return JSON.parse(json);
	} catch {
		return undefined;
	}
}

/** Call it before the first screen is drawn. */
export async function loadChoices(): Promise<void> {
	// Without its library the app looks as it does at first. The screens say what is wrong.
	const saved = await commands.choices().catch(() => []);
	kept = new Map(saved.map(({ name, value }) => [name, parse(value)]));
	for (const choice of all) choice.load();
}

export class Choice<T> {
	readonly #name: ChoiceName;
	readonly #read: (saved: unknown) => T;
	#current: T;
	#isSaving = false;

	/** `read` makes something useful of whatever was saved, and of `undefined` if nothing was. */
	constructor(name: ChoiceName, read: (saved: unknown) => T) {
		this.#name = name;
		this.#read = read;
		this.#current = $state.raw(read(kept.get(name)));
		all.push(this);
	}

	get current(): T {
		return this.#current;
	}

	set current(value: T) {
		this.#current = value;
		void this.#save();
	}

	load(): void {
		this.#current = this.#read(kept.get(this.#name));
	}

	/** One after the other, so that the newest is saved last. Those that a newer one replaced meanwhile are left out. */
	async #save(): Promise<void> {
		if (this.#isSaving) return;
		this.#isSaving = true;
		let saved: T;
		do {
			saved = this.#current;
			// One that can't be saved holds until the app is closed. The log says why.
			await commands.keepChoice(this.#name, JSON.stringify(saved)).catch(() => {});
		} while (saved !== this.#current);
		this.#isSaving = false;
	}
}

/** Of a saved object, its fields. */
export const fieldsOf = <T>(saved: unknown) => Object(saved) as Partial<Record<keyof T, unknown>>;

/** What was saved, if it is one of these. */
export const oneOf = <T>(choices: readonly T[], saved: unknown, otherwise: T): T =>
	choices.includes(saved as T) ? (saved as T) : otherwise;
