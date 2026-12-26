import { redirect } from '@sveltejs/kit';
import { recovery } from '#lib/backup/recovery.svelte.ts';
import { loadChoices } from '#lib/choices.svelte.ts';
import { appearance } from '#lib/design/appearance.svelte.ts';
import { firstStart } from '#lib/first-start/first-start.svelte.ts';
import { remembered } from '#lib/layout/remembered.svelte.ts';
import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
import { destinationOf } from '#lib/shell/navigation.ts';
import type { LayoutLoad } from './$types';

// Single-page app inside Tauri: no server rendering, no prerendering.
export const ssr = false;
export const prerender = false;

let started = false;

/** The app starts with the player's text size, on the screen that was open last (FR-APP-09, FR-APP-11). */
export const load: LayoutLoad = async ({ url }) => {
	if (started) return;
	started = true;
	// The page mirrors by its `dir` (NFR-I18N-04).
	document.documentElement.lang = getLocale();
	document.documentElement.dir = getTextDirection();
	// If the library can't be used, or not yet, the layout shows why, and nothing else can be read.
	await recovery.load();
	if (recovery.problem || recovery.isPreparing) return;
	await loadChoices();
	await Promise.all([appearance.start(), firstStart.load()]);
	const last = remembered.screen ? destinationOf(remembered.screen) : undefined;
	if (url.pathname === '/' && last && last.href !== '/') redirect(307, last.href);
};
