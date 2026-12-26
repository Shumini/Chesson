/** Checks a player's name at a site while it is typed (UF-01). */

import type { SiteDto as Site } from '#lib/bindings.ts';

/** What the site said. `missing` is a name that nobody has there, `unknown` one that couldn't be asked for. */
export type Answer =
	{ kind: 'found'; name: string } | { kind: 'missing'; reason: string } | { kind: 'unknown'; reason: string };

/** Asks a site for a name. */
export type Ask = (site: Site, name: string) => Promise<Answer>;

/** How long the player stops typing before the site is asked. */
const PAUSE_MS = 600;

export class NameCheck {
	readonly site: Site;
	/** What is in the field. */
	text = $state('');
	/** What is known about it. `null` while nobody has asked yet. */
	answer = $state.raw<Answer | null>(null);
	/** The name that the site is asked for right now. */
	asked = $state<string | null>(null);

	readonly #ask: Ask;
	#timer: ReturnType<typeof setTimeout> | undefined;
	/** Counts what was typed, so that an answer to something older is known. */
	#typed = 0;

	constructor(site: Site, ask: Ask) {
		this.site = site;
		this.#ask = ask;
	}

	/** The name to fetch the games of. `null` if there is none, or nobody has it. */
	get wanted(): string | null {
		if (this.answer?.kind === 'found') return this.answer.name;
		return this.answer?.kind === 'missing' ? null : this.text.trim() || null;
	}

	type = (text: string): void => {
		this.text = text;
		this.#typed += 1;
		this.answer = null;
		this.asked = null;
		clearTimeout(this.#timer);
		const name = text.trim();
		if (name) this.#timer = setTimeout(() => void this.#check(name), PAUSE_MS);
	};

	async #check(name: string): Promise<void> {
		const typed = this.#typed;
		this.asked = name;
		const answer = await this.#ask(this.site, name);
		// The player may have typed on, also something else and then the same name again.
		if (this.#typed !== typed) return;
		this.asked = null;
		this.answer = answer;
	}
}
