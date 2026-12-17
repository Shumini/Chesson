import { MediaQuery } from 'svelte/reactivity';

/**
 * Mirrors the OS "increase contrast" preference onto `<html data-contrast>`, which switches the
 * colour tokens in app.css to the high-contrast theme (light or dark, following the mode).
 * Call it during component initialisation; the effect is cleaned up with the component.
 */
export function followContrastPreference(root: HTMLElement = document.documentElement): void {
	const prefersMore = new MediaQuery('prefers-contrast: more');
	$effect(() => {
		root.dataset.contrast = prefersMore.current ? 'more' : 'normal';
	});
}
