<!--
	@component
	The player's accounts on the Settings screen (UF-02): what each one is doing, and how often they sync.
-->
<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import { formatSource } from '#lib/library/format.ts';
	import { filtersText, status, type Account } from './format.ts';

	interface Props {
		/** `null` while they are being read. */
		accounts: Account[] | null;
		syncEveryHours: number | null;
		error?: string | null;
		/** The time now. */
		now: number;
		onadd: () => void;
		onedit: (account: Account) => void;
		onremove: (account: Account) => void;
		onsync: (account: Account) => void;
		ondetails: (account: Account) => void;
		oninterval: (hours: number | null) => void;
	}

	let {
		accounts,
		syncEveryHours,
		error = null,
		now,
		onadd,
		onedit,
		onremove,
		onsync,
		ondetails,
		oninterval
	}: Props = $props();

	const intervals = [
		{ value: '1', label: 'Every hour' },
		{ value: '6', label: 'Every 6 hours' },
		{ value: '24', label: 'Every day' },
		{ value: '', label: 'Only when I ask' }
	];
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>Accounts</Card.Title>
		<Card.Description>
			Chesson fetches your games from Chess.com and Lichess, and then only the new ones.
		</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if accounts && accounts.length > 0}
			<ul class="divide-y rounded-sm border">
				{#each accounts as account (account.id)}
					{@const { sync } = account}
					{@const isBusy = sync.kind === 'queued' || sync.kind === 'running'}
					{@const filters = filtersText(account.filters)}
					{@const label = `${account.name} at ${formatSource(account.site)}`}
					<!-- With large text in a small window, the buttons go below. -->
					<li class="flex flex-wrap items-start justify-end gap-2 py-2 pr-1 pl-3 compact:py-1">
						<div class="grid min-w-0 flex-1 basis-1/2 gap-1">
							<p class="wrap-anywhere">
								<span class="font-medium">{account.name}</span>
								<span class="text-muted-foreground">{formatSource(account.site)}</span>
							</p>
							<p
								class={[
									'wrap-anywhere tabular-nums',
									sync.kind === 'failed' ? 'text-destructive' : 'text-muted-foreground'
								]}
							>
								{status(account, now)}
							</p>
							{#if sync.kind === 'running' && sync.report.of}
								<Progress aria-label="Progress of {label}" max={sync.report.of} value={sync.report.done} />
							{/if}
							{#if filters}
								<p class="wrap-anywhere text-muted-foreground">Only {filters}</p>
							{/if}
						</div>
						{#if sync.kind === 'failed'}
							<Button variant="outline" size="xs" onclick={() => onsync(account)}>
								Retry<span class="sr-only">&nbsp;{label}</span>
							</Button>
						{/if}
						<DropdownMenu.Root>
							<DropdownMenu.Trigger>
								{#snippet child({ props })}
									<Button variant="ghost" size="icon-xs" aria-label="Options for {label}" {...props}>
										<EllipsisIcon />
									</Button>
								{/snippet}
							</DropdownMenu.Trigger>
							<DropdownMenu.Content class="w-auto" align="end">
								<DropdownMenu.Item disabled={isBusy} onSelect={() => onsync(account)}>
									Fetch new games now
								</DropdownMenu.Item>
								{#if 'report' in sync}
									<DropdownMenu.Item onSelect={() => ondetails(account)}>
										Show the last sync
									</DropdownMenu.Item>
								{/if}
								<DropdownMenu.Item onSelect={() => onedit(account)}>Edit</DropdownMenu.Item>
								<DropdownMenu.Item variant="destructive" onSelect={() => onremove(account)}>
									Remove
								</DropdownMenu.Item>
							</DropdownMenu.Content>
						</DropdownMenu.Root>
					</li>
				{/each}
			</ul>
		{/if}
		<Button variant="outline" class="justify-self-start" onclick={onadd}>Add an account</Button>
		{#if accounts && accounts.length > 0}
			<SettingMenu
				name="Fetch new games"
				help="When Chesson starts, and while it is open."
				options={intervals}
				value={String(syncEveryHours ?? '')}
				onchange={(value) => oninterval(value === '' ? null : Number(value))}
			/>
		{/if}
	</Card.Content>
</Card.Root>
