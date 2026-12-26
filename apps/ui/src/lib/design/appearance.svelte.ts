/**
 * Colour theme, text size and density (FR-APP-09, FR-UI-09). Every size in the app is in rem, so the root's font size
 * changes all of them.
 */

import { setMode } from 'mode-watcher';
import { commands } from '#lib/bindings.ts';
import { Choice, oneOf } from '#lib/choices.svelte.ts';

/** The text sizes on offer, in percent (NFR-A11Y-05). */
export const TEXT_SIZES = [100, 110, 125, 150, 175, 200] as const;

/** `system` follows the system, also in its contrast. `contrast` is light or dark, as the system is. */
export const COLOUR_THEMES = ['system', 'light', 'dark', 'contrast'] as const;
export type ColourTheme = (typeof COLOUR_THEMES)[number];

const DENSITIES = ['comfortable', 'compact'] as const;
export type Density = (typeof DENSITIES)[number];

const within = (percent: number) => Math.min(Math.max(Math.round(percent), 100), 200);

class Appearance {
	#theme = new Choice('colourTheme', (saved) => oneOf(COLOUR_THEMES, saved, 'system'));
	#chosen = new Choice('textSize', (saved) =>
		typeof saved === 'number' && saved > 0 ? within(saved) : null
	);
	#system = $state(100);
	#density = new Choice('density', (saved) => oneOf(DENSITIES, saved, 'comfortable'));

	get theme(): ColourTheme {
		return this.#theme.current;
	}

	set theme(theme: ColourTheme) {
		this.#theme.current = theme;
		this.#paint();
	}

	/** The system's own text size in percent, as far as the app follows it. */
	get system(): number {
		return this.#system;
	}

	/** The text size that the player chose, in percent, or `null` for the system's. */
	get textSize(): number | null {
		return this.#chosen.current;
	}

	set textSize(percent: number | null) {
		this.#chosen.current = percent;
		this.#apply();
	}

	/** Touch screens have the sizes for fingers, whatever this is. */
	get density(): Density {
		return this.#density.current;
	}

	set density(density: Density) {
		this.#density.current = density;
		this.#apply();
	}

	/** Call it once the choices are loaded and before the first screen is drawn, so that nothing jumps. */
	async start(): Promise<void> {
		this.#paint();
		await this.#follow();
		// The player may come back from the system's settings.
		window.addEventListener('focus', () => void this.#follow());
	}

	async #follow(): Promise<void> {
		// The app also works at the normal size if the system doesn't answer.
		const scale = await commands.takeOverTextScale().catch(() => null);
		this.#system = within((scale ?? 1) * 100);
		this.#apply();
	}

	/** Lightness, for the page and for the frame of the window. `contrast.svelte.ts` does the contrast. */
	#paint(): void {
		const lightness = this.theme === 'light' || this.theme === 'dark' ? this.theme : null;
		setMode(lightness ?? 'system');
		// The page has its colours even if the frame keeps those of the system.
		commands.setWindowTheme(lightness).catch(() => {});
	}

	#apply(): void {
		const root = document.documentElement;
		root.style.fontSize = `${this.textSize ?? this.#system}%`;
		root.dataset.density = this.density;
	}
}

export const appearance = new Appearance();
