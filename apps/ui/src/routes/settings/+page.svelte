<script lang="ts">
	import { onMount } from 'svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import AccountsCard from '#lib/accounts/AccountsCard.svelte';
	import { engineOptions } from '#lib/analyze/analyze.svelte.ts';
	import EngineCard from '#lib/analyze/EngineCard.svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import BackgroundCard from '#lib/jobs/BackgroundCard.svelte';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import MyNamesCard from '#lib/library/MyNamesCard.svelte';
	import { myNames } from '#lib/library/names.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import NetworkCard from '#lib/network/NetworkCard.svelte';
	import { m } from '#lib/paraglide/messages.js';

	let now = $state(Date.now());

	onMount(() => {
		void myNames.load();
		void engineOptions.load();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_settings() })}</title>
</svelte:head>

<main class="size-full overflow-y-auto">
	<div class="mx-auto flex w-full max-w-xl flex-col gap-6 p-4 sm:p-6 compact:gap-3">
		<h1 class="text-2xl font-semibold">{m.screen_settings()}</h1>
		<AccountsCard
			accounts={accounts.all}
			syncEveryHours={accounts.syncEveryHours}
			token={accounts.token}
			error={accounts.error}
			{now}
			onadd={() => (accounts.window = { kind: 'add' })}
			onedit={(account) => (accounts.window = { kind: 'edit', account })}
			ondetails={accounts.showDetails}
			onremove={accounts.remove}
			onsync={accounts.sync}
			oninterval={accounts.setInterval}
			ontoken={() => (accounts.window = { kind: 'token' })}
			ontokenretry={accounts.retryToken}
			ontokenremove={accounts.removeToken}
		/>
		<DisplayCard />
		<EngineCard settings={engineOptions.settings} error={engineOptions.error} onchange={engineOptions.set} />
		<MyNamesCard names={myNames.all} error={myNames.error} onmark={myNames.mark} />
		{#if network.error}
			<p class="text-destructive" role="alert">{network.error}</p>
		{/if}
		{#if network.settings}
			{@const { offline, notifications, automaticReviews, hosts } = network.settings}
			<BackgroundCard
				activity={jobs.activity}
				{notifications}
				{automaticReviews}
				onautomaticreviews={network.setAutomaticReviews}
				onjobs={jobs.show}
				onnotifications={network.setNotifications}
			/>
			<NetworkCard {offline} {hosts} onoffline={network.setOffline} />
		{/if}
	</div>
</main>
