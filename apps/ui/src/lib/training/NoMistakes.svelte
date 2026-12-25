<!--
	@component
	The player's own mistakes, as long as there are none to train with: why, and what the player can do (UF-06 E1).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import type { State } from './mistakes.svelte.ts';
	import { MODES } from './mode.svelte.ts';
	import ModeHeading from './ModeHeading.svelte';

	interface Props {
		counts: State;
	}

	let { counts }: Props = $props();

	/** There are reviewed games, but nobody knows which player is the one at this computer. */
	const isUnknown = $derived(counts.reviewed > 0 && counts.mine === 0);
	const text = $derived(
		isUnknown ? m.mistakes_whose() : counts.mine > 0 ? m.mistakes_none_clear() : m.mistakes_none_reviewed()
	);
</script>

<EmptyScreen title={MODES.mistakes} {text} pieces>
	{#snippet heading()}<ModeHeading now="mistakes" />{/snippet}
	{#snippet actions()}
		{#if isUnknown}
			<Button size="lg" href="/settings/profile">{m.mistakes_open_profile()}</Button>
		{:else}
			<Button size="lg" href="/history">{m.screen_review_choose()}</Button>
		{/if}
	{/snippet}
</EmptyScreen>
