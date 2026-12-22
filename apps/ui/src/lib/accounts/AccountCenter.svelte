<!--
	@component
	Accounts, from every screen: their windows, and a message when a sync ends that the player asked for. Sits once in
	the root layout.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { formatSource } from '#lib/library/format.ts';
	import AccountDialog from './AccountDialog.svelte';
	import { accounts, type AccountWindow } from './accounts.svelte.ts';
	import { syncSummary } from './format.ts';
	import SyncDialog from './SyncDialog.svelte';

	onMount(() => {
		void accounts.watch(({ id, site, name, sync }) => {
			const details = { label: 'Details', onClick: () => (accounts.window = { kind: 'details', id }) };
			if (sync.kind === 'failed') {
				// It stays until the player has seen it.
				toast.error(`${name}: ${sync.reason}`, { duration: Infinity, action: details });
			} else if (sync.kind === 'done') {
				toast.success(`${formatSource(site)}: ${syncSummary(sync.report)}.`, { action: details });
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
	const detailed = $derived(
		shown?.kind === 'details'
			? accounts.all?.find(({ id }) => shown?.kind === 'details' && id === shown.id)
			: undefined
	);
</script>

{#key shown}
	{#if shown?.kind === 'add'}
		<AccountDialog {open} onsave={accounts.add} onclose={close} />
	{:else if shown?.kind === 'edit'}
		{@const { account } = shown}
		<AccountDialog
			{open}
			{account}
			onsave={(_, name, filters) => accounts.change(account, name, filters)}
			onclose={close}
		/>
	{:else if detailed && 'report' in detailed.sync}
		<SyncDialog {open} account={detailed} report={detailed.sync.report} onclose={close} />
	{/if}
{/key}
