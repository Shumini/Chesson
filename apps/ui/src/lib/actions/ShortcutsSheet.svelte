<!--
	@component
	The shortcuts sheet (FR-APP-05): every shortcut of the app, also those of other screens.
-->
<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { actionIds, boardKeys, catalogue, GROUPS, type ActionId } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { whereOf } from './keys.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	interface Props {
		open: boolean;
	}

	let { open = $bindable() }: Props = $props();

	const ids = $derived(actionIds.filter((id) => shortcuts.of(id) !== undefined));
	const isOnBoard = (id: ActionId) => whereOf(shortcuts.of(id)!) === 'board';
	const rowsOf = (part: ActionId[]) =>
		part.map((id) => ({ label: catalogue[id].label, keys: shortcuts.keys(id)! }));

	const groups = $derived([
		...[...new Set(ids.map((id) => catalogue[id].group))].map((group) => ({
			name: GROUPS[group],
			rows: rowsOf(ids.filter((id) => catalogue[id].group === group && !isOnBoard(id)))
		})),
		{ name: m.action_group_on_board(), rows: [...rowsOf(ids.filter(isOnBoard)), ...boardKeys] }
	]);
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{m.action_show_shortcuts()}</Dialog.Title>
			<Dialog.Description>{m.shortcuts_change_in_settings()}</Dialog.Description>
		</Dialog.Header>
		<div class="-mb-6 gap-12 sm:columns-2">
			{#each groups.filter(({ rows }) => rows.length > 0) as { name, rows } (name)}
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
