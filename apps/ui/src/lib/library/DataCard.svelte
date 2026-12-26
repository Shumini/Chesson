<!--
	@component
	Where the player's data is, on the Settings screen: the one file, its size and its folder, which the player can
	change (FR-DAT-09).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { formatBytes } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { DataFile } from './data-file.svelte.ts';

	interface Props {
		/** `null` until it is known. */
		file: DataFile | null;
		error?: string | null;
		onopen: () => void;
		/** Lets the player choose another folder. */
		onmove: () => void;
		/** To the folder that it was in at first. */
		onmoveback: () => void;
	}

	let { file, error = null, onopen, onmove, onmoveback }: Props = $props();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.data_title()}</h2></Card.Title>
		<Card.Description>{m.data_help()}</Card.Description>
	</Card.Header>
	<Card.Content>
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if file}
			<dl class="grid gap-3 compact:gap-2">
				<div>
					<dt class="font-medium">{m.data_file()}</dt>
					<!-- A path is written from left to right in every language. -->
					<dd dir="ltr" class="text-start wrap-anywhere text-muted-foreground select-text">{file.path}</dd>
				</div>
				<div>
					<dt class="font-medium">{m.data_size()}</dt>
					<dd class="text-muted-foreground tabular-nums">{formatBytes(file.bytes)}</dd>
				</div>
			</dl>
			<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
				<Button variant="outline" onclick={onopen}>{m.data_open_folder()}</Button>
				{#if file.canMove}
					<Button variant="outline" onclick={onmove}>{m.data_move()}</Button>
					{#if file.isMoved}
						<Button variant="outline" onclick={onmoveback}>{m.data_move_back()}</Button>
					{/if}
				{/if}
			</div>
		{/if}
	</Card.Content>
</Card.Root>
