<!--
	@component
	What is new since the version that the player had before (FR-LIC-05, UF-15).
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { News } from './news.ts';

	interface Props {
		/** The versions, the newest first. `null` closes the window. */
		news: readonly News[] | null;
		onclose: () => void;
	}

	let { news, onclose }: Props = $props();

	/** Stays while the window fades out. */
	let shown = $state.raw(untrack(() => news));
	$effect.pre(() => {
		if (news) shown = news;
	});
</script>

<Dialog.Root bind:open={() => news !== null, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.updates_news_title({ app: APP_NAME })}</Dialog.Title>
		</Dialog.Header>
		{#each shown ?? [] as { version, changes } (version)}
			<section class="grid gap-2">
				<h3 class="font-medium text-muted-foreground tabular-nums">
					{m.updates_news_version({ version })}
				</h3>
				<ul class="grid list-disc gap-2 ps-6">
					{#each changes as change (change)}
						<li>{change}</li>
					{/each}
				</ul>
			</section>
		{/each}
		<Dialog.Footer>
			<Button onclick={onclose}>{m.updates_news_close()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
