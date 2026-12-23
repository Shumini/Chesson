import { MediaQuery } from 'svelte/reactivity';
import { appearance } from './appearance.svelte.ts';

const prefersMore = new MediaQuery('prefers-contrast: more');

/** Whether the app has its high-contrast colours: the player chose them, or the system asks for more contrast. */
export const highContrast = {
	get current(): boolean {
		return appearance.theme === 'contrast' || prefersMore.current;
	}
};

/**
 * Mirrors `highContrast` onto `<html data-contrast>`, which switches the colour tokens in app.css to the
 * high-contrast theme (light or dark, following the mode).
 * Call it during component initialisation; the effect is cleaned up with the component.
 */
export function followContrastPreference(root: HTMLElement = document.documentElement): void {
	$effect(() => {
		root.dataset.contrast = highContrast.current ? 'more' : 'normal';
	});
}
