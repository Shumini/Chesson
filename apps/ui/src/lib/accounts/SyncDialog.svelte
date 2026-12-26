<!--
	@component
	What the last sync of an account did: what was imported, and what was skipped and why (UF-02).
-->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { copyText } from '#lib/clipboard.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { formatSource } from '#lib/library/format.ts';
	import { gamesAdded, isLarge } from '#lib/library/report.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { skipped, syncReportText, syncSummary, type Account, type SyncReport } from './format.ts';

	interface Props {
		open: boolean;
		account: Account;
		report: SyncReport;
		/** Has all games reviewed. Offered after a sync that brought many. */
		onreviewall?: () => void;
		onclose: () => void;
	}

	let { open, account, report, onreviewall, onclose }: Props = $props();

	const reasons = $derived(skipped(report));

	const focus: Attachment<HTMLElement> = (button) => button.focus();

	async function copy() {
		await copyText(
			async () => syncReportText(account, report),
			m.common_report_copied(),
			m.common_report_not_copied()
		);
	}
</script>

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>
				{m.accounts_name_at({ name: account.name, site: formatSource(account.site) })}
			</Dialog.Title>
			<Dialog.Description>{m.common_sentence({ text: syncSummary(report) })}</Dialog.Description>
		</Dialog.Header>
		{#if account.sync.kind === 'failed'}
			<p class="text-destructive">{account.sync.reason}</p>
		{/if}
		{#if reasons.length > 0}
			<div>
				<p class="font-medium">{m.accounts_skipped()}</p>
				<ul class="list-inside list-disc">
					{#each reasons as reason (reason)}
						<li>{reason}</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if report.problems.length > 0}
			<ScrollArea class="flex max-h-72 flex-col rounded-sm border" viewportLabel={m.common_problems()}>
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
				<Button variant="outline" onclick={copy}>{m.common_copy_report()}</Button>
			{/if}
			{#if onreviewall && isLarge(gamesAdded(report.totals))}
				<Button variant="outline" onclick={onreviewall}>{m.review_many_all()}</Button>
			{/if}
			<Button {@attach focus} onclick={onclose}>{m.common_done()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
