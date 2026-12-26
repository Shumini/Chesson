<!--
	@component
	What is in a backup, and what is lost from the screen when it is restored (FR-DAT-04, FR-APP-14).
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { formatCount, formatMoment } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { OfferedBackup } from './backups.svelte.ts';

	interface Props {
		/** `null` closes the window. */
		backup: OfferedBackup | null;
		/** Why it could not be restored. */
		error?: string | null;
		isRestoring?: boolean;
		/** The folder that the library is in or should be, if it can't be used and the player has moved it there. */
		movedTo?: string | null;
		onrestore: () => void;
		onclose: () => void;
	}

	let { backup, error = null, isRestoring = false, movedTo = null, onrestore, onclose }: Props = $props();

	/** Stays while the window fades out. */
	let shown = $state.raw(untrack(() => backup));
	$effect.pre(() => {
		if (backup) shown = backup;
	});
</script>

{#snippet fact(name: string, value: string)}
	<dt class="text-muted-foreground">{name}</dt>
	<dd class="font-medium tabular-nums">{value}</dd>
{/snippet}

<Dialog.Root bind:open={() => backup !== null, (value) => !value && onclose()}>
	<Dialog.Content>
		{#if shown}
			{@const { madeAt, games, appVersion } = shown.contents}
			<Dialog.Header>
				<Dialog.Title>{m.backup_preview_title()}</Dialog.Title>
				<Dialog.Description>
					{#if shown.gamesNow !== null}
						{m.backup_preview_replaces({ app: APP_NAME, count: shown.gamesNow })}
					{:else if movedTo !== null}
						{m.backup_preview_replaces_moved({ app: APP_NAME, folder: movedTo })}
					{:else}
						{m.backup_preview_replaces_damaged()}
					{/if}
				</Dialog.Description>
			</Dialog.Header>
			<dl class="grid grid-cols-names gap-x-4 gap-y-1 rounded-sm border p-3">
				{#if madeAt !== null}{@render fact(m.backup_made(), formatMoment(madeAt))}{/if}
				{@render fact(m.backup_games(), formatCount(games))}
				{#if appVersion !== null}{@render fact(m.backup_version({ app: APP_NAME }), appVersion)}{/if}
			</dl>
			{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
			<Dialog.Footer>
				<Button variant="outline" disabled={isRestoring} onclick={onclose}>{m.common_cancel()}</Button>
				<Button disabled={isRestoring} onclick={onrestore}>
					{isRestoring ? m.backup_restoring() : m.backup_restore_now()}
				</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
