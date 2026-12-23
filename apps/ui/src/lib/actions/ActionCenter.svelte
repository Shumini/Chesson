<!--
	@component
	Shortcuts, the command palette and the shortcuts sheet, on every screen. Sits once in the root layout.
-->
<script lang="ts">
	import { sections, type Section } from '#lib/settings/sections.ts';
	import { destinations, type Destination } from '#lib/shell/navigation.ts';
	import CommandPalette from './CommandPalette.svelte';
	import { actions, offerActions, type Handlers } from './registry.svelte.ts';
	import ShortcutsSheet from './ShortcutsSheet.svelte';

	interface Props {
		/** Opens a screen, or a section of Settings. */
		navigate: (href: Destination['href'] | Section['href']) => void;
	}

	let { navigate }: Props = $props();

	let paletteOpen = $state(false);
	let shortcutsOpen = $state(false);

	const goTo: Handlers = Object.fromEntries([
		...destinations.map(({ id, href }) => [`go-${id}`, { run: () => navigate(href) }]),
		...sections.map(({ id, href }) => [`settings-${id}`, { run: () => navigate(href) }])
	]);

	offerActions({
		...goTo,
		'show-commands': { run: () => (paletteOpen = true) },
		'show-shortcuts': { run: () => (shortcutsOpen = true) }
	});
</script>

<svelte:window onkeydown={(event) => actions.onKeydown(event)} />

<CommandPalette registry={actions} bind:open={paletteOpen} />
<ShortcutsSheet bind:open={shortcutsOpen} onchange={() => actions.run('settings-shortcuts')} />
