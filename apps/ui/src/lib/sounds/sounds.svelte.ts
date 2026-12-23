/**
 * Which sounds the app plays, and how loud (FR-UI-08, FR-APP-09). They belong to this computer's speakers, so the
 * webview keeps the choice, like the text size (`design/appearance.svelte.ts`).
 */

import { playSound, type SoundName } from './player.ts';

export const SOUNDS = ['move', 'capture', 'check'] as const satisfies readonly SoundName[];

export interface SoundSettings extends Record<SoundName, boolean> {
	/** All of them. */
	on: boolean;
	/** From 0 to 100. */
	volume: number;
}

export const DEFAULT_SOUNDS: SoundSettings = { on: true, volume: 60, move: true, capture: true, check: true };

const KEY = 'chesson.sounds';

function read(): SoundSettings {
	let saved: Partial<Record<keyof SoundSettings, unknown>>;
	try {
		saved = Object(JSON.parse(localStorage.getItem(KEY) ?? '{}')) as typeof saved;
	} catch {
		saved = {};
	}
	const { volume } = saved;
	return {
		on: saved.on !== false,
		volume:
			typeof volume === 'number' && volume >= 0 && volume <= 100 ? Math.round(volume) : DEFAULT_SOUNDS.volume,
		move: saved.move !== false,
		capture: saved.capture !== false,
		check: saved.check !== false
	};
}

/** What a move sounds like: the most special of its sounds that is on. */
export function soundOf(move: { san: string; isCheck: boolean }, settings: SoundSettings): SoundName | null {
	if (!settings.on) return null;
	if (move.isCheck && settings.check) return 'check';
	if (move.san.includes('x') && settings.capture) return 'capture';
	return settings.move ? 'move' : null;
}

class Sounds {
	#current = $state.raw(read());

	get current(): SoundSettings {
		return this.#current;
	}

	change = (change: Partial<SoundSettings>): void => {
		this.#current = { ...this.#current, ...change };
		localStorage.setItem(KEY, JSON.stringify(this.#current));
	};

	/** Plays a sound for a player who chooses it, also one that is off. */
	try = (name: SoundName): void => {
		void playSound(name, this.#current.volume / 100);
	};

	/** Call it when a move is made on the board, also when the player goes forward through a game. */
	playMove(move: { san: string; isCheck: boolean }): void {
		const name = soundOf(move, this.#current);
		if (name && this.#current.volume > 0) this.try(name);
	}
}

export const sounds = new Sounds();
