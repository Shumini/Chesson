<script lang="ts">
	import { onMount } from 'svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import AccountsCard from '#lib/accounts/AccountsCard.svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import MyNamesCard from '#lib/library/MyNamesCard.svelte';
	import { myNames } from '#lib/library/names.svelte.ts';

	let now = $state(Date.now());

	onMount(() => {
		void myNames.load();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});
</script>

<svelte:head>
	<title>Settings · Chesson</title>
</svelte:head>

<main class="size-full overflow-y-auto">
	<div class="mx-auto flex w-full max-w-xl flex-col gap-6 p-6 compact:gap-3">
		<h1 class="text-2xl font-semibold">Settings</h1>
		<AccountsCard
			accounts={accounts.all}
			syncEveryHours={accounts.syncEveryHours}
			error={accounts.error}
			{now}
			onadd={() => (accounts.window = { kind: 'add' })}
			onedit={(account) => (accounts.window = { kind: 'edit', account })}
			ondetails={({ id }) => (accounts.window = { kind: 'details', id })}
			onremove={accounts.remove}
			onsync={accounts.sync}
			oninterval={accounts.setInterval}
		/>
		<DisplayCard />
		<MyNamesCard names={myNames.all} error={myNames.error} onmark={myNames.mark} />
	</div>
</main>
