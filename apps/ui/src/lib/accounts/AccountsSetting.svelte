<!--
	@component
	The player's accounts, in their profile on the Settings screen (UF-02, FR-APP-18): what each one is doing, and how
	often they sync.
-->
<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import { formatSource } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { filtersText, status, type Account, type Token } from './format.ts';
	import TokenSetting from './TokenSetting.svelte';

	interface Props {
		/** `null` while they are being read. */
		accounts: Account[] | null;
		syncEveryHours: number | null;
		/** The personal token for Lichess. */
		token: Token;
		error?: string | null;
		/** The time now. */
		now: number;
		/** The player has the app offline. */
		offline?: boolean;
		onadd: () => void;
		onedit: (account: Account) => void;
		onremove: (account: Account) => void;
		onsync: (account: Account) => void;
		ondetails: (account: Account) => void;
		oninterval: (hours: number | null) => void;
		ontoken: () => void;
		ontokenretry: () => void;
		ontokenremove: () => void;
	}

	let {
		accounts,
		syncEveryHours,
		token,
		error = null,
		now,
		offline = false,
		onadd,
		onedit,
		onremove,
		onsync,
		ondetails,
		oninterval,
		ontoken,
		ontokenretry,
		ontokenremove
	}: Props = $props();

	const id = $props.id();

	const intervals = [
		{ value: '1', label: m.accounts_every_hour() },
		{ value: '6', label: m.accounts_every_6_hours() },
		{ value: '24', label: m.accounts_every_day() },
		{ value: '', label: m.accounts_on_request() }
	];

	const hasAccounts = $derived(accounts !== null && accounts.length > 0);
	/** Nobody else needs to know that there are tokens. */
	const showsToken = $derived(token.kind !== 'none' || accounts?.some(({ site }) => site === 'lichess'));
</script>

<section class="grid gap-4 border-t pt-4 compact:gap-3 compact:pt-3" aria-labelledby={id}>
	<div>
		<h3 {id} class="text-base font-bold">{m.accounts_title()}</h3>
		<p class="text-muted-foreground">{m.accounts_about({ app: APP_NAME })}</p>
	</div>
	{#if error}
		<p class="text-destructive" role="alert">{error}</p>
	{/if}
	{#if accounts && accounts.length > 0}
		<ul class="divide-y rounded-sm border">
			{#each accounts as account (account.id)}
				{@const { sync } = account}
				{@const isBusy = sync.kind === 'queued' || sync.kind === 'running'}
				{@const filters = filtersText(account.filters)}
				{@const label = m.accounts_name_at({ name: account.name, site: formatSource(account.site) })}
				<!-- With large text in a small window, the buttons go below. -->
				<li class="flex flex-wrap items-start justify-end gap-2 py-2 pe-1 ps-3 compact:py-1">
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
							{status(account, now, offline)}
						</p>
						{#if sync.kind === 'running' && sync.report.of}
							<Progress
								aria-label={m.common_progress_of({ name: label })}
								max={sync.report.of}
								value={sync.report.done}
							/>
						{/if}
						{#if filters}
							<p class="wrap-anywhere text-muted-foreground">{m.accounts_only({ filters })}</p>
						{/if}
					</div>
					{#if sync.kind === 'failed'}
						<Button
							variant="outline"
							size="xs"
							aria-label={m.accounts_retry({ account: label })}
							onclick={() => onsync(account)}
						>
							{m.common_retry()}
						</Button>
					{/if}
					<DropdownMenu.Root>
						<DropdownMenu.Trigger>
							{#snippet child({ props })}
								<Button
									variant="ghost"
									size="icon-xs"
									aria-label={m.accounts_options({ account: label })}
									{...props}
								>
									<EllipsisIcon />
								</Button>
							{/snippet}
						</DropdownMenu.Trigger>
						<DropdownMenu.Content class="w-auto" align="end">
							<DropdownMenu.Item disabled={isBusy} onSelect={() => onsync(account)}>
								{m.accounts_fetch_now()}
							</DropdownMenu.Item>
							{#if 'report' in sync}
								<DropdownMenu.Item onSelect={() => ondetails(account)}>
									{m.accounts_show_last()}
								</DropdownMenu.Item>
							{/if}
							<DropdownMenu.Item onSelect={() => onedit(account)}>{m.accounts_edit()}</DropdownMenu.Item>
							<DropdownMenu.Item variant="destructive" onSelect={() => onremove(account)}>
								{m.common_remove()}
							</DropdownMenu.Item>
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				</li>
			{/each}
		</ul>
	{/if}
	<Button variant="outline" class="justify-self-start" onclick={onadd}>{m.accounts_add()}</Button>
	{#if hasAccounts || showsToken}
		<SettingRows>
			{#if hasAccounts}
				<SettingMenu
					name={m.accounts_interval()}
					help={m.accounts_interval_help({ app: APP_NAME })}
					options={intervals}
					value={String(syncEveryHours ?? '')}
					onchange={(value) => oninterval(value === '' ? null : Number(value))}
				/>
			{/if}
			{#if showsToken}
				<TokenSetting {token} onset={ontoken} onretry={ontokenretry} onremove={ontokenremove} />
			{/if}
		</SettingRows>
	{/if}
</section>
