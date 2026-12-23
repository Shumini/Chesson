<!-- Story fixture: Settings in the app's frame, with the command palette. It follows the links itself. -->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import SectionCards from '#lib/settings/SectionCards.svelte';
	import { sections } from '#lib/settings/sections.ts';
	import SettingsScreen from '#lib/settings/SettingsScreen.svelte';
	import AppShell from '#lib/shell/AppShell.svelte';

	interface Props {
		/** The address that it starts with. */
		start?: string;
		/** Told of every address that is opened. */
		onpath?: (path: string) => void;
	}

	let { start = '/settings', onpath }: Props = $props();

	let path = $state(untrack(() => start));
	const section = $derived(sections.find(({ href }) => href === path));

	let settings: SettingsScreen | undefined;

	/** As SvelteKit does it, which takes the focus off the link first. */
	async function open(href: string, reset = true) {
		if (reset && document.activeElement instanceof HTMLElement) document.activeElement.blur();
		path = href;
		onpath?.(href);
		await tick();
		if (path === href) settings?.arrive();
	}

	// Unless Settings has gone on to a section by itself, which ends the first navigation.
	onMount(() => {
		if (path === start) settings?.arrive();
	});

	const followsLinks: Attachment<HTMLElement> = (element) => {
		const follow = (event: MouseEvent) => {
			const href = (event.target as Element).closest('a')?.getAttribute('href');
			if (!href) return;
			event.preventDefault();
			void open(href);
		};
		element.addEventListener('click', follow);
		return () => element.removeEventListener('click', follow);
	};
</script>

<ActionCenter navigate={(href) => void open(href)} />
<div class="h-screen bg-background" {@attach followsLinks}>
	<AppShell {path}>
		<SettingsScreen bind:this={settings} {section} onopen={({ href }) => void open(href, false)}>
			{#snippet children(id)}
				<SectionCards section={id} />
			{/snippet}
		</SettingsScreen>
	</AppShell>
</div>
