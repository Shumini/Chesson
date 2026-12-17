<script lang="ts">
	import '../app.css';
	import { ModeWatcher } from 'mode-watcher';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Light/dark (mode-watcher) and high contrast follow the OS until the app has its own setting.
	followContrastPreference();
</script>

<svelte:head>
	<title>Chesson</title>
</svelte:head>

<!-- The head script only helps server-rendered pages; this is a client-only SPA under a strict CSP. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />

{@render children()}
