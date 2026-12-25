<!--
	@component
	The heading of the Train screen: the name of the mode, which opens the menu with the others.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { onMount } from 'svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { mode, MODES, type Mode } from './mode.svelte.ts';

	interface Props {
		/** The mode of this screen. */
		now: Mode;
	}

	let { now }: Props = $props();

	let heading = $state<HTMLElement>();

	export function focus(): void {
		heading?.focus({ preventScroll: true });
	}
	// The keys of the board work from here, and a screen reader begins here.
	onMount(focus);

	const to = (other: Mode) => ({ run: () => (mode.now = other), disabled: () => now === other });
	offerActions({ 'train-rated': to('rated'), 'train-rush': to('rush'), 'train-mistakes': to('mistakes') });
</script>

<h1 bind:this={heading} tabindex="-1" class="text-base font-bold outline-none">
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button variant="outline" {...props}>
					<span class="text-base font-bold">{MODES[now]}</span>
					<ChevronDownIcon data-icon="inline-end" />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start">
			<DropdownMenu.RadioGroup
				aria-label={m.training_mode()}
				bind:value={() => now, (value) => (mode.now = value as Mode)}
			>
				{#each Object.entries(MODES) as [value, name] (value)}
					<DropdownMenu.RadioItem {value} closeOnSelect>{name}</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</h1>
