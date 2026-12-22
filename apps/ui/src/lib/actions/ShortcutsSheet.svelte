<!--
	@component
	The shortcuts sheet (FR-APP-05): every shortcut of the app, also those of other screens.
-->
<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { actionIds, boardKeys, catalogue, type ActionInfo } from './catalogue.ts';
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
		...[...new Set(infos.map(({ group }) => group))].map((name) => ({
			name,
			rows: rowsOf(infos.filter(({ group, where }) => group === name && where !== 'board'))
		})),
		{
			name: 'While the board has the focus',
			rows: [...rowsOf(infos.filter(({ where }) => where === 'board')), ...boardKeys]
		}
	];
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="max-h-full overflow-y-auto sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>Keyboard shortcuts</Dialog.Title>
		</Dialog.Header>
		<div class="-mb-6 gap-12 sm:columns-2">
			{#each groups as { name, rows } (name)}
				<section class="grid break-inside-avoid gap-2 pb-6">
					<h3 class="font-medium text-muted-foreground">{name}</h3>
					<dl class="grid gap-2">
						{#each rows as { label, keys } (label)}
							<div class="flex items-center justify-between gap-4">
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
