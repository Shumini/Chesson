<!--
  Text entry for moves, for keyboard and screen-reader users who prefer typing to the board grid.
  It only collects text; Rust's `playMove` parses it, in SAN ("Nf3") or UCI ("g1f3").
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** Play the typed move; resolve to true when it was played so the field clears. */
		onsubmit: (move: string) => boolean | Promise<boolean>;
		/** Why the last typed move was not played, shown under the field; null when there is nothing to report. */
		error?: string | null;
		disabled?: boolean;
	}

	let { onsubmit, error = null, disabled = false }: Props = $props();

	const uid = $props.id();
	let value = $state('');
	let busy = $state(false);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const move = value.trim();
		if (!move || busy) return;
		busy = true;
		try {
			if (await onsubmit(move)) value = '';
		} finally {
			busy = false;
		}
	}
</script>

<form class="flex flex-col gap-2" onsubmit={submit}>
	<label for="{uid}-move" class="text-sm font-medium">{m.board_type_move()}</label>
	<div class="flex gap-2">
		<Input
			id="{uid}-move"
			bind:value
			{disabled}
			type="text"
			maxlength={16}
			autocomplete="off"
			autocapitalize="off"
			spellcheck={false}
			dir="ltr"
			aria-invalid={error ? true : undefined}
			aria-describedby={error ? `${uid}-hint ${uid}-error` : `${uid}-hint`}
			class="h-10 font-mono"
		/>
		<Button type="submit" size="lg" {disabled} loading={busy}>{m.board_play()}</Button>
	</div>
	<p id="{uid}-hint" class="text-sm text-muted-foreground">{m.board_type_move_help()}</p>
	{#if error}
		<p id="{uid}-error" class="text-sm text-destructive" role="alert">{error}</p>
	{/if}
</form>
