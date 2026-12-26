<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import { APP_NAME } from '#lib/app-name.ts';
	import { m } from '#lib/paraglide/messages.js';
	import SectionCards from '#lib/settings/SectionCards.svelte';
	import { sectionOf } from '#lib/settings/sections.ts';
	import SettingsScreen from '#lib/settings/SettingsScreen.svelte';

	const section = $derived(sectionOf(page.params.section));
	let screen: SettingsScreen | undefined;

	afterNavigate(() => screen?.arrive());
</script>

<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: section?.label ?? m.screen_settings() })}</title>
</svelte:head>

<SettingsScreen
	bind:this={screen}
	{section}
	onopen={({ href }) => void goto(href, { replace: true, reset: false })}
>
	{#snippet children(id)}
		<SectionCards section={id} />
	{/snippet}
</SettingsScreen>
