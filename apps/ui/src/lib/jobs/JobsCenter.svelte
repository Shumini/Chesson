<!--
	@component
	The jobs panel, from every screen. Sits once in the root layout.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import type { ImportStateDto_Serialize as ImportState } from '#lib/bindings.ts';
	import ImportDialog from '#lib/library/ImportDialog.svelte';
	import { network } from '#lib/network/network.svelte.ts';
	import type { Job } from './format.ts';
	import { jobs } from './jobs.svelte.ts';
	import JobsSheet from './JobsSheet.svelte';

	onMount(() => void jobs.watch());

	const names = $derived(new Map(accounts.all?.map(({ id, name }) => [id, name])));

	let now = $state(Date.now());
	$effect(() => {
		if (!jobs.open) return;
		now = Date.now();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});

	/** The import whose report is open. It is another window than that of a new import, which has one of its own. */
	let report = $state.raw<ImportState | null>(null);
	let showsReport = $state(false);
	const closeReport = () => (showsReport = false);

	/** The details open on top of the panel, which is there again once they are closed. */
	async function showDetails({ id, work }: Job) {
		if (work.kind === 'import') {
			const found = await jobs.report(id);
			if (!found) return;
			report = found;
			showsReport = true;
			return;
		}
		if (work.kind === 'review') return;
		const account = accounts.all?.find(({ id }) => id === work.account);
		if (account) accounts.showDetails(account);
	}
</script>

<JobsSheet
	open={jobs.open}
	jobs={jobs.all}
	accounts={names}
	error={jobs.error}
	{now}
	offline={network.settings?.offline}
	onchange={jobs.change}
	ondetails={showDetails}
	onclose={() => (jobs.open = false)}
/>

{#if report}
	<ImportDialog state={report} open={showsReport} onclose={closeReport} />
{/if}
