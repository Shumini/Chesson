<!--
	@component
	Accounts, from every screen: their windows, and a message when a sync ends that the player asked for. Sits once in
	the root layout.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { formatSource } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import AccountDialog from './AccountDialog.svelte';
	import { accounts, type AccountWindow } from './accounts.svelte.ts';
	import { syncOutcome } from './format.ts';
	import SyncDialog from './SyncDialog.svelte';
	import TokenDialog from './TokenDialog.svelte';

	onMount(() => {
		void accounts.watch((account) => {
			const { site, name, sync } = account;
			const details = { label: m.common_details(), onClick: () => accounts.showDetails(account) };
			if (sync.kind === 'failed') {
				// It stays until the player has seen it.
				toast.error(m.accounts_outcome({ site: name, outcome: sync.reason }), {
					duration: Infinity,
					action: details
				});
			} else if (sync.kind === 'done') {
				toast.success(m.common_sentence({ text: syncOutcome(site, sync.report) }), { action: details });
			}
		});
	});

	/** The window to show. It stays the same while it fades out. */
	let shown = $state.raw<AccountWindow | null>(null);
	$effect.pre(() => {
		if (accounts.window) shown = accounts.window;
	});
	const open = $derived(accounts.window !== null);
	const close = () => (accounts.window = null);
</script>

{#key shown}
	{#if shown?.kind === 'add'}
		<AccountDialog {open} onsave={accounts.add} oncancel={accounts.cancelLookup} onclose={close} />
	{:else if shown?.kind === 'edit'}
		{@const { account } = shown}
		<AccountDialog
			{open}
			{account}
			onsave={(_, name, filters) => accounts.change(account, name, filters)}
			oncancel={accounts.cancelLookup}
			onclose={close}
		/>
	{:else if shown?.kind === 'token'}
		<TokenDialog {open} onsave={accounts.setToken} oncancel={accounts.cancelLookup} onclose={close} />
	{:else if shown?.kind === 'details'}
		<SyncDialog {open} account={shown.account} report={shown.report} onclose={close} />
	{/if}
{/key}
