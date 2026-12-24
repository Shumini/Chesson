<!--
	@component
	The shortcuts sheet (FR-APP-05): every shortcut of the app, also those of other screens.
-->
<script lang="ts">
	import { flushSync } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { actionIds, boardKeys, catalogue, groups, type ActionId } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { whereOf } from './keys.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	interface Props {
		open: boolean;
		/** Opens the section of Settings where the shortcuts can be changed. */
		onchange: () => void;
	}

	let { open = $bindable(), onchange }: Props = $props();

	const onBoard = $derived(
		actionIds.filter((id) => {
			const shortcut = shortcuts.of(id);
			return shortcut !== undefined && whereOf(shortcut) === 'board';
		})
	);
	const rowsOf = (ids: ActionId[]) =>
		ids.flatMap((id) => {
			const keys = shortcuts.keys(id);
			return keys ? [{ label: catalogue[id].label, keys }] : [];
		});
	const parts = $derived([
		...groups.map(({ name, ids }) => ({ name, rows: rowsOf(ids.filter((id) => !onBoard.includes(id))) })),
		{ name: m.action_group_on_board(), rows: [...rowsOf(onBoard), ...boardKeys] }
	]);
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{m.action_show_shortcuts()}</Dialog.Title>
			<Button
				variant="link"
				class="min-h-7 self-start px-0"
				onclick={() => {
					// Closes first, which puts the focus back where it was. Settings then takes it to the section.
					flushSync(() => (open = false));
					onchange();
				}}
			>
				{m.shortcuts_change_in_settings()}
			</Button>
		</Dialog.Header>
		<div class="-mb-6 gap-12 sm:columns-2">
			{#each parts.filter(({ rows }) => rows.length > 0) as { name, rows } (name)}
				<section class="grid break-inside-avoid gap-2 pb-6">
					<h3 class="font-medium text-muted-foreground">{name}</h3>
					<dl class="grid gap-2">
						{#each rows as { label, keys } (label)}
							<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
								<dt>{label}</dt>
								<dd class="shrink-0"><Keys {keys} /></dd>
							</div>
						{/each}
					</dl>
				</section>
			{/each}
		</div>
	</Dialog.Content>
</Dialog.Root>
