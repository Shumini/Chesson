<!--
	@component
	The player's own names (FR-IMP-10): accounts, and the names they play under over the board.
-->
<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** `null` while they are being read. */
		names: string[] | null;
		error?: string | null;
		onmark: (name: string, mine: boolean) => void;
	}

	let { names, error = null, onmark }: Props = $props();

	let name = $state('');
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{m.names_title()}</Card.Title>
		<Card.Description>
			{m.names_about()}
		</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if names && names.length > 0}
			<ul class="divide-y rounded-sm border">
				{#each names as mine (mine)}
					<li class="flex items-center gap-2 py-1 pe-1 ps-3 compact:py-0">
						<span class="me-auto wrap-anywhere">{mine}</span>
						<Button
							variant="ghost"
							size="icon-xs"
							aria-label={m.names_remove({ name: mine })}
							onclick={() => onmark(mine, false)}
						>
							<XIcon />
						</Button>
					</li>
				{/each}
			</ul>
		{/if}
		<form
			class="flex gap-2"
			onsubmit={(event) => {
				event.preventDefault();
				if (name.trim() === '') return;
				onmark(name, true);
				name = '';
			}}
		>
			<Input aria-label={m.names_name()} placeholder={m.names_name()} spellcheck={false} bind:value={name} />
			<Button type="submit" variant="outline">{m.names_add()}</Button>
		</form>
	</Card.Content>
</Card.Root>
