<!--
	@component
	Shows where the library moves to, and warns of a folder that a cloud service synchronises (FR-DAT-09).
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { OfferedFolder } from './data-file.svelte.ts';

	interface Props {
		/** `null` closes the window. */
		folder: OfferedFolder | null;
		/** The file as it is now. */
		from?: string;
		/** Why it could not be moved. */
		error?: string | null;
		isMoving?: boolean;
		onmove: () => void;
		onclose: () => void;
	}

	let { folder, from, error = null, isMoving = false, onmove, onclose }: Props = $props();

	/** Stays while the window fades out. */
	let shown = $state.raw(untrack(() => folder));
	$effect.pre(() => {
		if (folder) shown = folder;
	});
</script>

{#snippet place(name: string, path: string)}
	<div>
		<dt class="text-muted-foreground">{name}</dt>
		<!-- A path is written from left to right in every language. -->
		<dd dir="ltr" class="text-start font-medium wrap-anywhere select-text">{path}</dd>
	</div>
{/snippet}

<Dialog.Root bind:open={() => folder !== null, (value) => !value && onclose()}>
	<Dialog.Content>
		{#if shown}
			<Dialog.Header>
				<Dialog.Title>{m.move_title()}</Dialog.Title>
				<Dialog.Description>{m.move_about({ app: APP_NAME })}</Dialog.Description>
			</Dialog.Header>
			<dl class="grid gap-2 rounded-sm border p-3">
				{#if from}{@render place(m.move_from(), from)}{/if}
				{@render place(m.move_to(), shown.path)}
			</dl>
			{#if shown.isSynced}
				<p class="flex gap-2">
					<TriangleAlertIcon class="mt-1 size-4 shrink-0" aria-hidden="true" />
					{m.move_synced({ app: APP_NAME })}
				</p>
			{/if}
			{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
			<Dialog.Footer>
				<Button variant="outline" disabled={isMoving} onclick={onclose}>{m.common_cancel()}</Button>
				<Button disabled={isMoving} onclick={onmove}>
					{isMoving ? m.move_moving() : m.move_now()}
				</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
