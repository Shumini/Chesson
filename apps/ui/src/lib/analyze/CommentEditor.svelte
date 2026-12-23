<!--
	@component
	Writes what the player thinks of a move (FR-ANA-03). It is in the panel, because nothing may cover the board.
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** What it is about, such as `2. Nf3`. Empty for the start position. */
		about: string;
		comment: string;
		onsave: (comment: string) => void;
		oncancel: () => void;
	}

	let { about, comment, onsave, oncancel }: Props = $props();

	const uid = $props.id();
	// The text in the field, from the moment on that the player changes it.
	let text = $derived(comment);

	const focus = (field: HTMLElement) => field.querySelector('textarea')?.focus();
</script>

<form
	class="grid gap-2"
	{@attach focus}
	onsubmit={(event) => {
		event.preventDefault();
		onsave(text);
	}}
>
	<label for="{uid}-comment" class="text-sm font-medium">
		{about ? m.analysis_comment_on({ move: about }) : m.analysis_comment_on_start()}
	</label>
	<Textarea
		id="{uid}-comment"
		bind:value={text}
		dir="auto"
		rows={3}
		onkeydown={(event) => {
			if (event.key === 'Escape') {
				event.preventDefault();
				oncancel();
			} else if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
				event.preventDefault();
				onsave(text);
			}
		}}
	/>
	<div class="flex flex-wrap gap-2">
		<Button type="submit">{m.analysis_save_comment()}</Button>
		<Button variant="outline" onclick={oncancel}>{m.common_cancel()}</Button>
	</div>
</form>
