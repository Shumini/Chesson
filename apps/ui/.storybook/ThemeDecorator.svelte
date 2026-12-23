<!--
	Applies the toolbar theme the way the app does: `.dark` (mode-watcher in the app) and
	`data-contrast` (the prefers-contrast hook) on <html>. The direction of the text is on <html> as well.
-->
<script lang="ts">
	import { BitsConfig } from 'bits-ui';
	import { setMode } from 'mode-watcher';
	import { untrack, type Snippet } from 'svelte';
	import { direction } from './direction.svelte.ts';

	let { dark, contrast, children }: { dark: boolean; contrast: boolean; children: Snippet } = $props();

	$effect.pre(() => {
		document.documentElement.dir = direction.current;
	});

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

<BitsConfig dir={direction.current}>
	{@render children()}
</BitsConfig>
