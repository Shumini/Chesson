<!--
	@component
	The jobs panel, from every screen. Sits once in the root layout.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import { imports } from '#lib/library/import.svelte.ts';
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

	function showDetails({ work }: Job) {
		jobs.open = false;
		if (work.kind === 'import') {
			imports.open = true;
			return;
		}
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
	onchange={jobs.change}
	ondetails={showDetails}
	onclose={() => (jobs.open = false)}
/>
