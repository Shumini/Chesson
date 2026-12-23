<!-- The seals for the kinds of moves (FR-UI-03), in the sizes in which the app shows them. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect } from 'storybook/test';
	import { LABELS, type Label } from '#lib/review/labels.ts';
	import Seal from '#lib/review/Seal.svelte';

	const { Story } = defineMeta({ title: 'Review/Seals' });

	const KINDS = Object.keys(LABELS) as Label[];
	const SIZES = ['size-seal', 'size-7', 'size-10', 'size-art'];
	const GROUNDS = ['bg-board-light', 'bg-board-dark', 'bg-board-highlight', 'bg-primary'];
</script>

<!-- Verifies: FR-UI-03, FR-ACC-05 -->
<Story
	name="Kinds"
	play={async ({ canvasElement }) => {
		const drawn = [...canvasElement.querySelectorAll('[data-slot=seal].size-art')];
		await expect(drawn).toHaveLength(KINDS.length);
		// Without colours, the sign and the edge of the wax still tell them apart.
		const paths = (seal: Element) => [...seal.querySelectorAll('path')].map((path) => path.getAttribute('d'));
		await expect(new Set(drawn.map((seal) => paths(seal).join())).size).toBe(KINDS.length);
	}}
>
	<div class="grid gap-6 p-6">
		<ul class="flex flex-wrap gap-6 rounded-lg bg-card p-6 shadow-2">
			{#each KINDS as kind (kind)}
				<li class="grid justify-items-center gap-2 text-sm font-medium">
					<Seal {kind} class="size-art" />
					{LABELS[kind]}
				</li>
			{/each}
		</ul>
		{#each SIZES.slice(0, 3) as size (size)}
			<div class="flex flex-wrap items-center gap-2">
				{#each KINDS as kind (kind)}<Seal {kind} class={size} />{/each}
			</div>
		{/each}
		<div class="flex flex-wrap" data-board="tournament">
			{#each GROUNDS as ground (ground)}
				<div class={['flex flex-wrap gap-1 p-2', ground]}>
					{#each KINDS as kind (kind)}<Seal {kind} class="size-7" />{/each}
				</div>
			{/each}
		</div>
	</div>
</Story>
