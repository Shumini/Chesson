<!--
	@component
	The shortcuts sheet (FR-APP-05): every shortcut of the app, also those of other screens.
-->
<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { actionIds, boardKeys, catalogue, GROUPS, type ActionInfo } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { keyLabels } from './keys.ts';

	interface Props {
		open: boolean;
	}

	let { open = $bindable() }: Props = $props();

	const infos = actionIds.map((id) => catalogue[id]).filter(({ shortcut }) => shortcut !== undefined);
	const rowsOf = (part: ActionInfo[]) =>
		part.map(({ label, shortcut }) => ({ label, keys: keyLabels(shortcut!) }));

	const groups = [
		...[...new Set(infos.map(({ group }) => group))].map((id) => ({
			name: GROUPS[id],
			rows: rowsOf(infos.filter(({ group, where }) => group === id && where !== 'board'))
		})),
		{
			name: m.action_group_on_board(),
			rows: [...rowsOf(infos.filter(({ where }) => where === 'board')), ...boardKeys]
		}
	];
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{m.action_show_shortcuts()}</Dialog.Title>
		</Dialog.Header>
		<div class="-mb-6 gap-12 sm:columns-2">
			{#each groups as { name, rows } (name)}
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
