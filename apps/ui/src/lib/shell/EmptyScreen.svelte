<!--
	@component
	A screen that has nothing to show yet: what will be here, and what the player can do to get it (FR-APP-06).
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { DEFAULT_BOARD_THEME, DEFAULT_PALETTE, DEFAULT_PIECE_SET, pieceImage } from '#lib/board/theme.ts';

	interface Props {
		/** The screen's name, its heading. */
		title: string;
		/** Stands in the place of the name, if it does more than naming the screen. It has the `h1`. */
		heading?: Snippet;
		/** What will be here and what unlocks it. */
		text: string;
		/** Shows a few pieces above the text, on the screens that greet the player. */
		pieces?: boolean;
		/** Buttons for the next step. */
		actions?: Snippet;
	}

	let { title, heading, text, pieces = false, actions }: Props = $props();
</script>

<main
	data-slot="empty-screen"
	class="flex size-full flex-col items-center justify-center-safe gap-6 overflow-y-auto p-6 text-center"
>
	{#if pieces}
		<div
			aria-hidden="true"
			data-slot="empty-screen-pieces"
			data-board={DEFAULT_BOARD_THEME}
			class="flex max-w-full shrink-0 items-end rounded-lg bg-board-dark px-4 pt-3 pb-4"
		>
			{#each ['b', 'n', 'q'] as const as role (role)}
				<img
					src={pieceImage(DEFAULT_PIECE_SET, DEFAULT_PALETTE, 'w', role)}
					alt=""
					class={['aspect-square h-auto min-w-0', role === 'n' ? 'size-art-large' : 'size-art']}
					draggable="false"
				/>
			{/each}
		</div>
	{/if}
	<div class="grid justify-items-center gap-2">
		{#if heading}{@render heading()}{:else}<h1 class="text-2xl font-bold">{title}</h1>{/if}
		<p class="max-w-md text-balance text-muted-foreground">{text}</p>
	</div>
	{@render actions?.()}
</main>

<style>
	/* It stands on an edge like the buttons, in the deep tone of its squares. */
	[data-slot='empty-screen-pieces'] {
		box-shadow:
			inset 0 -5px 0 var(--board-coord-halo),
			var(--elevation-2);
	}
</style>
