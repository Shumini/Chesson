<!--
	@component
	Takes a personal token for Lichess (FR-IMP-03). It stays open until Lichess knows the token and the system's keychain
	has it.
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		open: boolean;
		/** Saves it, and returns why that failed, if it did. */
		onsave: (token: string) => Promise<string | null>;
		/** Gives up on saving, because the window is closed. */
		oncancel: () => void;
		onclose: () => void;
	}

	let { open, onsave, oncancel, onclose }: Props = $props();

	let token = $state('');
	let isSaving = $state(false);
	let error = $state<string | null>(null);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (isSaving || token.trim() === '') return;
		isSaving = true;
		error = null;
		const problem = await onsave(token);
		// Closed meanwhile, it must not close the window that is open now.
		if (!isSaving) return;
		isSaving = false;
		error = problem;
		if (problem === null) close();
	}

	function close() {
		if (isSaving) {
			isSaving = false;
			oncancel();
		}
		// The window stays in memory while it is closed, and the token shouldn't.
		token = '';
		onclose();
	}
</script>

<Dialog.Root bind:open={() => open, (value) => !value && close()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.accounts_token()}</Dialog.Title>
			<Dialog.Description class="wrap-anywhere">
				{m.accounts_token_about({ app: APP_NAME })}
			</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={save}>
			<div class="grid gap-2">
				<label for="lichess-token" class="font-medium">{m.accounts_token_field()}</label>
				<!-- Hidden like a password, but no password for the system to save or fill in. -->
				<Input
					id="lichess-token"
					type="password"
					dir="ltr"
					autocomplete="off"
					aria-invalid={error !== null}
					aria-describedby={error === null ? undefined : 'token-error'}
					bind:value={token}
					oninput={() => (error = null)}
				/>
				{#if error}
					<p id="token-error" class="wrap-anywhere text-destructive" role="alert">{error}</p>
				{/if}
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={close}>{m.common_cancel()}</Button>
				<Button type="submit" disabled={isSaving || token.trim() === ''}>
					{isSaving ? m.accounts_token_checking() : m.accounts_save()}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
