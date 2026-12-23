<!--
	@component
	The command palette (FR-APP-04): everything the open screen offers, found by typing some of its letters.
-->
<script lang="ts">
	import { flushSync } from 'svelte';
	import * as Command from '#lib/components/ui/command/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { actionIds, catalogue, GROUPS } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { matches, whereOf } from './keys.ts';
	import type { ActionRegistry } from './registry.svelte.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	interface Props {
		registry: ActionRegistry;
		open: boolean;
	}

	let { registry, open = $bindable() }: Props = $props();

	const listId = $props.id();

	let search = $state('');
	/** The highlighted command. */
	let highlighted = $state('');
	// Every time the palette opens, it starts anew, also when it had no time to go away since the last time.
	$effect.pre(() => {
		if (!open) return;
		search = '';
		highlighted = '';
	});

	const groups = $derived.by(() => {
		const ids = registry.available.filter((id) => id !== 'show-commands');
		return [...new Set(actionIds.map((id) => catalogue[id].group))]
			.map((group) => ({ group, ids: ids.filter((id) => catalogue[id].group === group) }))
			.filter(({ ids }) => ids.length > 0);
	});
</script>

<Command.Dialog
	bind:open
	bind:value={highlighted}
	title={m.action_show_commands()}
	description={m.action_find_help()}
	vimBindings={false}
	onkeydown={(event) => {
		// The keys that open it close it as well, unless the search field has its own use for them.
		const shortcut = shortcuts.of('show-commands');
		if (shortcut === undefined || whereOf(shortcut) !== 'everywhere' || !matches(event, shortcut)) return;
		event.preventDefault();
		if (!event.repeat) open = false;
	}}
>
	<Command.Input
		bind:value={search}
		placeholder={m.action_find()}
		aria-label={m.action_find()}
		aria-controls={listId}
	/>
	<Command.List id={listId} aria-label={m.action_show_commands()}>
		{#each groups as { group, ids } (group)}
			<Command.Group heading={GROUPS[group]}>
				{#each ids as id (id)}
					{@const { label, keywords } = catalogue[id]}
					{@const keys = shortcuts.keys(id)}
					<Command.Item
						class="flex-wrap"
						value={label}
						{keywords}
						disabled={!registry.enabled(id)}
						onSelect={() => {
							// Closes first, which puts the focus back where it was. All in one go, because the clipboard can
							// be used only while a key press or click is handled.
							flushSync(() => (open = false));
							registry.run(id);
						}}
					>
						{label}
						{#if keys}
							<Command.Shortcut><Keys {keys} /></Command.Shortcut>
						{/if}
					</Command.Item>
				{/each}
			</Command.Group>
		{/each}
	</Command.List>
	<!-- Outside the list, where it would be a list entry that isn't an option. -->
	<Command.Empty>{m.action_none_found()}</Command.Empty>
</Command.Dialog>
