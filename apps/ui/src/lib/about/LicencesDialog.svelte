<!--
	@component
	The licences of everything in the app (FR-APP-15), each with its full text, and a field to find one.
-->
<script lang="ts">
	import SearchIcon from '@lucide/svelte/icons/search';
	import { APP_NAME } from '#lib/app-name.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as InputGroup from '#lib/components/ui/input-group/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { matching, type Licences } from './about.svelte.ts';
	import NoticeItem from './NoticeItem.svelte';

	interface Props {
		open: boolean;
		/** `null` until they are read. */
		licences: Licences | null;
		error?: string | null;
	}

	let { open = $bindable(), licences, error = null }: Props = $props();

	let text = $state('');
	const groups = $derived(
		licences
			? [
					{ name: m.licences_parts({ app: APP_NAME }), notices: matching(licences.parts, text) },
					{ name: m.licences_packages(), notices: matching(licences.packages, text) }
				].filter(({ notices }) => notices.length > 0)
			: []
	);
	const count = $derived(groups.reduce((sum, { notices }) => sum + notices.length, 0));
</script>

<Dialog.Root bind:open>
	<!-- It is as high as it can be, so that it stays where it is while the player searches. -->
	<Dialog.Content class="h-full content-start sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{m.about_licences()}</Dialog.Title>
			<Dialog.Description>{m.licences_help({ app: APP_NAME })}</Dialog.Description>
		</Dialog.Header>
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{:else if !licences}
			<div class="grid gap-2" aria-hidden="true">
				{#each { length: 8 }, i (i)}
					<Skeleton class="h-9 w-full" />
				{/each}
			</div>
		{:else}
			<div class="grid gap-2">
				<InputGroup.Root>
					<InputGroup.Input
						type="search"
						placeholder={m.licences_find()}
						aria-label={m.licences_find()}
						bind:value={text}
					/>
					<InputGroup.Addon><SearchIcon aria-hidden="true" /></InputGroup.Addon>
				</InputGroup.Root>
				<p class="text-muted-foreground tabular-nums" role="status">{m.licences_count({ count })}</p>
			</div>
			{#each groups as { name, notices } (name)}
				<section class="grid gap-2">
					<h3 class="font-medium text-muted-foreground">{name}</h3>
					<ul class="grid gap-2">
						{#each notices as notice (notice)}
							<li><NoticeItem {notice} texts={licences.texts} /></li>
						{/each}
					</ul>
				</section>
			{/each}
		{/if}
	</Dialog.Content>
</Dialog.Root>
