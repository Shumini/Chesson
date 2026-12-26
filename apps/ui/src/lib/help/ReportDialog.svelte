<!--
	@component
	The report of a problem (FR-APP-13): everything that is in it, to read before the player saves it. The app sends
	nothing.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ReportPart } from './help.svelte.ts';

	interface Props {
		open: boolean;
		/** `null` until they are put together. */
		parts: readonly ReportPart[] | null;
		error?: string | null;
		isSaving?: boolean;
		isSaved?: boolean;
		onsave: () => void;
		/** Opens the page where players write what doesn't work. */
		onwrite: () => void;
		onclose: () => void;
	}

	let {
		open,
		parts,
		error = null,
		isSaving = false,
		isSaved = false,
		onsave,
		onwrite,
		onclose
	}: Props = $props();
</script>

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{m.report_title()}</Dialog.Title>
			<Dialog.Description>{m.report_about({ app: APP_NAME })}</Dialog.Description>
		</Dialog.Header>
		<p>{m.report_look()}</p>
		{#if parts}
			<ul class="grid gap-2" aria-label={m.report_parts()}>
				{#each parts as { name, text } (name)}
					<li>
						<details class="group rounded-sm border">
							<summary
								class="flex min-h-9 cursor-pointer items-center gap-2 rounded-sm px-3 py-2 outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
							>
								<span dir="ltr" class="min-w-0 flex-1 text-start font-medium wrap-anywhere">{name}</span>
								<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
							</summary>
							<!-- Written for whoever reads the report, so it is English in every language of the app. -->
							<p
								dir="ltr"
								lang="en"
								class="border-t p-3 wrap-anywhere whitespace-pre-wrap text-muted-foreground tabular-nums select-text"
							>
								{text}
							</p>
						</details>
					</li>
				{/each}
			</ul>
		{:else if !error}
			<div class="grid gap-2" aria-hidden="true">
				<Skeleton class="h-9 w-full" />
				<Skeleton class="h-9 w-full" />
			</div>
		{/if}
		{#if error}<p class="wrap-anywhere text-destructive" role="alert">{error}</p>{/if}
		<p role="status" class="empty:hidden">{isSaved ? m.report_saved() : ''}</p>
		<Dialog.Footer>
			<Button variant="outline" onclick={onwrite}>
				{m.report_write()}
				<ExternalLinkIcon data-icon="inline-end" class="rtl:-scale-x-100" />
			</Button>
			<Button disabled={!parts || isSaving} onclick={onsave}>{m.report_save()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
