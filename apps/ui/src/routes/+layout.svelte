<script lang="ts">
	import '../app.css';
	import { ModeWatcher } from 'mode-watcher';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';
	import ImportCenter from '#lib/library/ImportCenter.svelte';
	import AppShell from '#lib/shell/AppShell.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Light/dark (mode-watcher) and high contrast follow the OS until the app has its own setting.
	followContrastPreference();
</script>

<!-- The head script only helps server-rendered pages; this is a client-only SPA under a strict CSP. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />
<ImportCenter />

<AppShell path={page.url.pathname} navigate={(href) => void goto(href)}>
	{@render children()}
</AppShell>
