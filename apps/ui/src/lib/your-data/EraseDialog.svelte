<!--
	@component
	Names what is lost when all data is deleted, and has the player type a word before it is (FR-DAT-06, FR-APP-14).
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	interface Props {
		open: boolean;
		error?: string | null;
		/** Why the Lichess token can't be deleted. */
		tokenStays?: string | null;
		isErasing?: boolean;
		onerase: (keepBackups: boolean) => void;
		onclose: () => void;
	}

	let { open, error = null, tokenStays = null, isErasing = false, onerase, onclose }: Props = $props();

	const id = $props.id();
	let typed = $state('');
	let alsoBackups = $state(false);

	/** Typing it is the point, not its capital letters. */
	const plain = (text: string) => text.trim().toLocaleLowerCase(getLocale());
	const isConfirmed = $derived(plain(typed) === plain(m.erase_word()));

	$effect.pre(() => {
		if (!open) return;
		typed = '';
		alsoBackups = false;
	});

	function erase(event: SubmitEvent) {
		event.preventDefault();
		if (isConfirmed && !isErasing) onerase(!alsoBackups);
	}
</script>

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.erase_question()}</Dialog.Title>
			<Dialog.Description>{m.erase_what_is_lost({ app: APP_NAME })}</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={erase}>
			<div>
				<label class="flex min-h-7 items-center gap-2 pointer-coarse:min-h-12">
					<Checkbox bind:checked={alsoBackups} disabled={isErasing} aria-describedby="{id}-backups" />
					{m.erase_backups()}
				</label>
				<p id="{id}-backups" class="text-muted-foreground">
					{alsoBackups ? m.erase_backups_go() : m.erase_backups_stay({ app: APP_NAME })}
				</p>
			</div>
			<div class="grid gap-2">
				<label for="{id}-word" class="font-medium">{m.erase_type_word({ word: m.erase_word() })}</label>
				<Input
					id="{id}-word"
					autocapitalize="off"
					autocomplete="off"
					autocorrect="off"
					spellcheck={false}
					disabled={isErasing}
					bind:value={typed}
				/>
			</div>
			{#if tokenStays}
				<p class="text-destructive" role="alert">{m.erase_token_stays({ reason: tokenStays })}</p>
			{/if}
			{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
			<Dialog.Footer>
				<Button variant="outline" disabled={isErasing} onclick={onclose}>{m.common_cancel()}</Button>
				<Button type="submit" variant="destructive" disabled={!isConfirmed || isErasing}>
					{#if isErasing}
						{m.erase_erasing()}
					{:else}
						{tokenStays ? m.erase_the_rest() : m.erase_now()}
					{/if}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
