<!--
	@component
	The player's personal token for Lichess (FR-IMP-03): whether there is one, and whether it works. The token itself is
	never shown, because only Rust and the system's keychain have it.
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Token } from './format.ts';

	interface Props {
		token: Token;
		onset: () => void;
		/** Reads the keychain again. */
		onretry: () => void;
		onremove: () => void;
	}

	let { token, onset, onretry, onremove }: Props = $props();

	const works = $derived(token.kind === 'none' || token.kind === 'sent');
	const help = $derived.by(() => {
		switch (token.kind) {
			case 'none':
				return m.accounts_token_none();
			case 'sent':
				return m.accounts_token_sent();
			case 'refused':
				return m.accounts_token_refused();
			case 'unreadable':
				return token.reason;
		}
	});
</script>

<!-- With large text in a small window, the buttons go below. -->
<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
	<div class="min-w-min flex-1 basis-1/2">
		<p class="font-medium">{m.accounts_token()}</p>
		<p class={['wrap-anywhere', works ? 'text-muted-foreground' : 'text-destructive']}>{help}</p>
	</div>
	<div class="flex flex-wrap gap-2">
		{#if token.kind !== 'none'}
			<Button variant="outline" onclick={onremove}>{m.accounts_token_remove()}</Button>
		{/if}
		{#if token.kind === 'none'}
			<Button variant="outline" onclick={onset}>{m.accounts_token_add()}</Button>
		{:else if token.kind === 'refused'}
			<Button variant="outline" onclick={onset}>{m.accounts_token_replace()}</Button>
		{:else if token.kind === 'unreadable'}
			<Button variant="outline" onclick={onretry}>{m.accounts_token_retry()}</Button>
		{/if}
	</div>
</div>
