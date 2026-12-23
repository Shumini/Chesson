<!--
	@component
	One part of the app with its licence. Its texts are drawn when it is opened, because all of them together are longer
	than a book.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { Notice } from './about.svelte.ts';

	interface Props {
		notice: Notice;
		/** The licence texts of all parts. */
		texts: readonly string[];
	}

	let { notice, texts }: Props = $props();

	let isOpen = $state(false);
</script>

<details class="group rounded-sm border" bind:open={isOpen}>
	<summary
		class="flex min-h-9 cursor-pointer items-center gap-2 rounded-sm px-3 py-2 outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
	>
		<span class="flex min-w-0 flex-1 flex-wrap items-baseline justify-between gap-x-4">
			<span class="wrap-anywhere">
				<span dir="ltr" class="font-medium">{notice.name}</span>
				{#if notice.version}
					<span dir="ltr" class="text-muted-foreground tabular-nums">{notice.version}</span>
				{/if}
			</span>
			<span dir="ltr" class="text-muted-foreground">{notice.licence}</span>
		</span>
		<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
	</summary>
	{#if isOpen}
		<!-- Names, addresses and licences are in English or Latin letters, whatever the language of the app is. -->
		<div dir="ltr" lang="en" class="grid gap-3 border-t p-3 select-text">
			{#if notice.authors || notice.source}
				<div class="text-muted-foreground">
					{#if notice.authors}<p class="wrap-anywhere">{notice.authors}</p>{/if}
					{#if notice.source}<p class="wrap-anywhere">{notice.source}</p>{/if}
				</div>
			{/if}
			{#each notice.texts as at (at)}
				<p class="wrap-anywhere whitespace-pre-wrap">{texts[at]}</p>
			{/each}
		</div>
	{/if}
</details>
