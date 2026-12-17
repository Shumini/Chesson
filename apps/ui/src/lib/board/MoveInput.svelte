<!--
  Text entry for moves, for keyboard and screen-reader users who prefer typing to the board grid.
  It only collects text; Rust's `playMove` parses it, in SAN ("Nf3") or UCI ("g1f3").
-->
<script lang="ts">
	interface Props {
		/** Play the typed move; resolve to true when it was played so the field clears. */
		onsubmit: (move: string) => boolean | Promise<boolean>;
		disabled?: boolean;
	}

	let { onsubmit, disabled = false }: Props = $props();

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

<form class="flex flex-wrap items-end gap-2" onsubmit={submit}>
	<div class="flex min-w-0 flex-1 flex-col gap-1">
		<label for="{uid}-move" class="text-sm font-medium">Type a move</label>
		<input
			id="{uid}-move"
			bind:value
			{disabled}
			type="text"
			maxlength="16"
			autocomplete="off"
			autocapitalize="off"
			spellcheck="false"
			aria-describedby="{uid}-hint"
			class="rounded-md bg-surface px-3 py-1.5 font-mono text-sm ring-1 ring-ink/15 focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-none disabled:opacity-40"
		/>
	</div>
	<button
		type="submit"
		disabled={disabled || busy}
		class="rounded-md bg-surface px-3 py-1.5 text-sm font-medium ring-1 ring-ink/15 hover:bg-square-light focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-none disabled:opacity-40"
	>
		Play
	</button>
	<p id="{uid}-hint" class="w-full text-sm text-ink-muted">For example Nf3, exd5, O-O or g1f3.</p>
</form>
