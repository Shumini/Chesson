<!--
	@component
	The command palette (FR-APP-04): everything the open screen offers, found by typing some of its letters.
-->
<script lang="ts">
	import * as Command from '#lib/components/ui/command/index.ts';
	import { actionIds, catalogue, type ActionId } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { keyLabels, matches } from './keys.ts';
	import type { ActionRegistry } from './registry.svelte.ts';

	interface Props {
		registry: ActionRegistry;
		open: boolean;
	}

	let { registry, open = $bindable() }: Props = $props();

	const listId = $props.id();

	/** Runs when the window has closed and the focus is back where it was, so that an action can move it. */
	let chosen: ActionId | null = null;

	const groups = $derived.by(() => {
		const ids = registry.available.filter((id) => id !== 'show-commands');
		return [...new Set(actionIds.map((id) => catalogue[id].group))]
			.map((group) => ({ group, ids: ids.filter((id) => catalogue[id].group === group) }))
			.filter(({ ids }) => ids.length > 0);
	});
</script>

<Command.Dialog
	bind:open
	title="Commands"
	description="Type to find a command, then press Enter."
	vimBindings={false}
	onkeydown={(event) => {
		// The keys that open it close it as well.
		if (!matches(event, catalogue['show-commands'].shortcut!)) return;
		event.preventDefault();
		open = false;
	}}
	onOpenChangeComplete={(isOpen) => {
		if (isOpen || !chosen) return;
		const id = chosen;
		chosen = null;
		registry.run(id);
	}}
>
	<Command.Input placeholder="Find a command" aria-label="Find a command" aria-controls={listId} />
	<Command.List id={listId} aria-label="Commands">
		{#each groups as { group, ids } (group)}
			<Command.Group heading={group}>
				{#each ids as id (id)}
					{@const { label, shortcut, keywords } = catalogue[id]}
					<Command.Item
						value={label}
						{keywords}
						disabled={!registry.enabled(id)}
						onSelect={() => {
							chosen = id;
							open = false;
						}}
					>
						{label}
						{#if shortcut}
							<Command.Shortcut><Keys keys={keyLabels(shortcut)} /></Command.Shortcut>
						{/if}
					</Command.Item>
				{/each}
			</Command.Group>
		{/each}
	</Command.List>
	<!-- Outside the list, where it would be a list entry that isn't an option. -->
	<Command.Empty>No matching commands.</Command.Empty>
</Command.Dialog>
