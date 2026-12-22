<script lang="ts">
	import '../app.css';
	import { ModeWatcher } from 'mode-watcher';
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';
	import ImportCenter from '#lib/library/ImportCenter.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import AppShell from '#lib/shell/AppShell.svelte';
	import { destinationOf } from '#lib/shell/navigation.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Light/dark (mode-watcher) and high contrast follow the OS until the app has its own setting.
	followContrastPreference();

	afterNavigate(({ to }) => {
		const destination = to && destinationOf(to.url.pathname);
		if (destination) remembered.screen = destination.href;
	});

	offerActions({ 'import-games': { run: imports.begin } });
</script>

<!-- The head script only helps server-rendered pages; this is a client-only SPA under a strict CSP. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />
<ImportCenter />
<ActionCenter navigate={(href) => void goto(href)} />

<AppShell path={page.url.pathname}>
	{@render children()}
</AppShell>
