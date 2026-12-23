<!--
	@component
	What the last sync of an account did: what was imported, and what was skipped and why (UF-02).
-->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { formatSource } from '#lib/library/format.ts';
	import { skipped, syncReportText, syncSummary, type Account, type SyncReport } from './format.ts';

	interface Props {
		open: boolean;
		account: Account;
		report: SyncReport;
		onclose: () => void;
	}

	let { open, account, report, onclose }: Props = $props();

	const reasons = $derived(skipped(report));

	const focus: Attachment<HTMLElement> = (button) => button.focus();

	async function copy() {
		try {
			await navigator.clipboard.writeText(syncReportText(account, report));
			toast.success('Report copied.');
		} catch {
			toast.error('Could not copy the report. Allow clipboard access and try again.');
		}
	}
</script>

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{account.name} at {formatSource(account.site)}</Dialog.Title>
			<Dialog.Description>{syncSummary(report)}.</Dialog.Description>
		</Dialog.Header>
		{#if account.sync.kind === 'failed'}
			<p class="text-destructive">{account.sync.reason}</p>
		{/if}
		{#if reasons.length > 0}
			<div>
				<p class="font-medium">Skipped</p>
				<ul class="list-inside list-disc">
					{#each reasons as reason (reason)}
						<li>{reason}</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if report.problems.length > 0}
			<ScrollArea class="flex max-h-72 flex-col rounded-sm border" viewportLabel="Problems">
				<ul class="grid gap-2 p-3">
					{#each report.problems as { what, reason }, i (i)}
						<li>
							{#if what}<p class="font-medium wrap-anywhere">{what}</p>{/if}
							<p class="wrap-anywhere text-muted-foreground">{reason}</p>
						</li>
					{/each}
				</ul>
			</ScrollArea>
		{/if}
		<Dialog.Footer>
			{#if report.problems.length > 0}
				<Button variant="outline" onclick={copy}>Copy report</Button>
			{/if}
			<Button {@attach focus} onclick={onclose}>Done</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
