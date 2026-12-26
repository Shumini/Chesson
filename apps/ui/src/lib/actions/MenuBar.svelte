<!--
	@component
	Keeps the menu bar of a Mac in step with what can be done on the open screen (FR-APP-17). It draws nothing. Sits once
	in the root layout, also while the library can't be opened.
-->
<script lang="ts">
	import { Channel } from '@tauri-apps/api/core';
	import { onMount } from 'svelte';
	import { commands } from '#lib/bindings.ts';
	import type { ActionId } from './catalogue.ts';
	import { menuBar } from './menu-bar.ts';
	import { actions } from './registry.svelte.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	/** A window on top of the screen keeps the shortcuts to itself, so its menus do nothing either. */
	let isCovered = $state(false);

	const menus = $derived(
		menuBar({
			shortcutOf: (id) => shortcuts.of(id),
			enabled: (id) => !isCovered && actions.enabled(id)
		})
	);

	onMount(() => {
		const chosen = new Channel<string>();
		chosen.onmessage = (id) => {
			if (!isCovered) actions.run(id as ActionId);
		};
		void commands.watchMenuBar(chosen);

		const look = () => (isCovered = document.querySelector('[role="dialog"]') !== null);
		const observer = new MutationObserver(look);
		// Windows are drawn at the end of the page, which can't scroll under them.
		observer.observe(document.body, { childList: true, attributeFilter: ['style'] });
		look();
		return () => observer.disconnect();
	});

	$effect(() => {
		const current = menus;
		// Going through a game changes what can be done many times a second.
		const timer = setTimeout(() => void commands.showMenuBar(current), 50);
		return () => clearTimeout(timer);
	});
</script>
