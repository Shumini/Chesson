<script lang="ts">
	import { onMount } from 'svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import AccountsSetting from '#lib/accounts/AccountsSetting.svelte';
	import ShortcutsCard from '#lib/actions/ShortcutsCard.svelte';
	import { engineOptions } from '#lib/analyze/analyze.svelte.ts';
	import EngineCard from '#lib/analyze/EngineCard.svelte';
	import BoardCard from '#lib/board/BoardCard.svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import BackgroundCard from '#lib/jobs/BackgroundCard.svelte';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import NetworkCard from '#lib/network/NetworkCard.svelte';
	import { data } from '#lib/library/data-file.svelte.ts';
	import DataCard from '#lib/library/DataCard.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { profile } from '#lib/profile/profile.svelte.ts';
	import ProfileCard from '#lib/profile/ProfileCard.svelte';
	import SoundsCard from '#lib/sounds/SoundsCard.svelte';

	let now = $state(Date.now());

	onMount(() => {
		void profile.load();
		void engineOptions.load();
		void data.load();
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
		<ProfileCard
			profile={profile.current}
			error={profile.error}
			onname={profile.setName}
			onmark={profile.mark}
		>
			<AccountsSetting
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
		</ProfileCard>
		<DisplayCard />
		<BoardCard />
		<SoundsCard />
		<ShortcutsCard />
		<EngineCard settings={engineOptions.settings} error={engineOptions.error} onchange={engineOptions.set} />
		{#if network.error}
			<p class="text-destructive" role="alert">{network.error}</p>
		{/if}
		{#if network.settings}
			{@const { offline, notifications, hosts } = network.settings}
			<BackgroundCard
				activity={jobs.activity}
				{notifications}
				onjobs={jobs.show}
				onnotifications={network.setNotifications}
			/>
			<NetworkCard {offline} {hosts} onoffline={network.setOffline} />
		{/if}
		<DataCard file={data.file} error={data.error} onopen={data.openFolder} />
	</div>
</main>
