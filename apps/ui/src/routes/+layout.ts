import { redirect } from '@sveltejs/kit';
import { remembered } from '#lib/layout/remembered.svelte.ts';
import { destinationOf } from '#lib/shell/navigation.ts';
import type { LayoutLoad } from './$types';

// Single-page app inside Tauri: no server rendering, no prerendering.
export const ssr = false;
export const prerender = false;

let started = false;

/** The app starts on the screen that was open last (FR-APP-11). */
export const load: LayoutLoad = ({ url }) => {
	if (started) return;
	started = true;
	const last = remembered.screen ? destinationOf(remembered.screen) : undefined;
	if (url.pathname === '/' && last && last.href !== '/') redirect(307, last.href);
};
