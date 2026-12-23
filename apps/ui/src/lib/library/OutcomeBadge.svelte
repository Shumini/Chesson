<!--
	@component
	How a game ended for the player: a green plus, a red minus or a grey equals sign (FR-ACC-05: the sign tells
	them apart without the colour).
-->
<script lang="ts" module>
	import type { Component } from 'svelte';
	import type { LucideProps } from '@lucide/svelte';
	import EqualIcon from '@lucide/svelte/icons/equal';
	import MinusIcon from '@lucide/svelte/icons/minus';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { tv } from 'tailwind-variants';
	import { m } from '#lib/paraglide/messages.js';
	import type { Outcome } from './format.ts';

	const NAMES: Record<Outcome, string> = {
		won: m.games_won(),
		lost: m.games_lost(),
		drawn: m.games_drawn()
	};
	const ICONS: Record<Outcome, Component<LucideProps>> = {
		won: PlusIcon,
		lost: MinusIcon,
		drawn: EqualIcon
	};
	const badge = tv({
		base: 'flex size-5 shrink-0 items-center justify-center rounded-sm',
		variants: {
			outcome: {
				won: 'bg-primary text-primary-foreground',
				// The red of a blunder is a clear red in dark mode too, where `destructive` is pink.
				lost: 'bg-move-blunder text-card',
				drawn: 'bg-muted-foreground text-card'
			}
		}
	});
</script>

<script lang="ts">
	let { outcome }: { outcome: Outcome } = $props();

	const Icon = $derived(ICONS[outcome]);
</script>

<span title={NAMES[outcome]} class={badge({ outcome })}>
	<Icon class="size-3.5" strokeWidth={3} aria-hidden="true" />
	<span class="sr-only">{NAMES[outcome]}</span>
</span>
