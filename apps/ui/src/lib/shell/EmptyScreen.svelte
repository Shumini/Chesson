<!--
	@component
	A screen that has nothing to show yet: what will be here, and what the player can do to get it (FR-APP-06).
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		/** The screen's name, its heading. */
		title: string;
		/** What will be here and what unlocks it. */
		text: string;
		/** Buttons for the next step. */
		actions?: Snippet;
	}

	let { title, text, actions }: Props = $props();
</script>

<main
	data-slot="empty-screen"
	class="flex size-full flex-col items-center justify-center gap-4 p-6 text-center"
>
	<h1 class="text-2xl font-semibold">{title}</h1>
	<p class="max-w-md text-balance text-muted-foreground">{text}</p>
	{@render actions?.()}
</main>
