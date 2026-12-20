<!-- Story fixture: the command palette as the app would use it, inline or as a Ctrl+K dialog. -->
<script lang="ts">
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import { on } from 'svelte/events';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Command from '#lib/components/ui/command/index.ts';
	import { Kbd } from '#lib/components/ui/kbd/index.ts';

	let {
		mode = 'inline',
		onSelect
	}: {
		mode?: 'inline' | 'dialog';
		onSelect: (command: string) => void;
	} = $props();

	let open = $state(false);

	function toggleOnShortcut(event: KeyboardEvent) {
		if (event.key === 'k' && (event.metaKey || event.ctrlKey)) {
			event.preventDefault();
			open = !open;
		}
	}
</script>

{#snippet commands()}
	<Command.Input placeholder="Type a command or search…" aria-label="Command" />
	<Command.List>
		<Command.Group heading="Game">
			<Command.Item onSelect={() => onSelect('new-game')}>
				<PlusIcon />New game<Command.Shortcut>Ctrl N</Command.Shortcut>
			</Command.Item>
			<Command.Item onSelect={() => onSelect('open-pgn')}>
				<FolderOpenIcon />Open PGN…<Command.Shortcut>Ctrl O</Command.Shortcut>
			</Command.Item>
		</Command.Group>
		<Command.Separator />
		<Command.Group heading="Board">
			<Command.Item onSelect={() => onSelect('flip-board')}>
				<FlipVerticalIcon />Flip board<Command.Shortcut>F</Command.Shortcut>
			</Command.Item>
			<Command.Item onSelect={() => onSelect('analyse')}>
				<SparklesIcon />Analyse position
			</Command.Item>
			<Command.Item disabled>
				<SettingsIcon />Engine settings
			</Command.Item>
		</Command.Group>
	</Command.List>
	<!-- Outside the list: inside it, the message would make the listbox hold a non-option. -->
	<Command.Empty>No matching commands.</Command.Empty>
{/snippet}

{#if mode === 'inline'}
	<Command.Root class="w-sm rounded-lg ring-1 ring-border" label="Command palette">
		{@render commands()}
	</Command.Root>
{:else}
	<p
		class="flex items-center gap-2 text-muted-foreground"
		{@attach () => on(window, 'keydown', toggleOnShortcut)}
	>
		Press <Kbd>Ctrl</Kbd><Kbd>K</Kbd> or
		<Button variant="outline" size="sm" onclick={() => (open = true)}>Open palette</Button>
	</p>
	<Command.Dialog bind:open>
		{@render commands()}
	</Command.Dialog>
{/if}
