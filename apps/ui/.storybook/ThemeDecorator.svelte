<!--
	Applies the toolbar theme the way the app does: `.dark` (mode-watcher in the app) and
	`data-contrast` (the prefers-contrast hook) on <html>.
-->
<script lang="ts">
	import { setMode } from 'mode-watcher';
	import { untrack, type Snippet } from 'svelte';

	let { dark, contrast, children }: { dark: boolean; contrast: boolean; children: Snippet } = $props();

	$effect.pre(() => {
		const root = document.documentElement;
		root.classList.toggle('dark', dark);
		root.style.colorScheme = dark ? 'dark' : 'light';
		root.dataset.contrast = contrast ? 'more' : 'normal';
		// Components that read mode-watcher (the Toaster) must agree with the toolbar.
		// untrack: setMode reads the persisted mode it writes, which would re-run this effect.
		untrack(() => setMode(dark ? 'dark' : 'light'));
	});
</script>

{@render children()}
