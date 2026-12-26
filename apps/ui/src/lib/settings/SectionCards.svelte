<!--
	@component
	What is in one section of Settings, with what it shows read from Rust when it opens.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { about } from '#lib/about/about.svelte.ts';
	import AboutCard from '#lib/about/AboutCard.svelte';
	import LicencesDialog from '#lib/about/LicencesDialog.svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import AccountsSetting from '#lib/accounts/AccountsSetting.svelte';
	import ShortcutsCard from '#lib/actions/ShortcutsCard.svelte';
	import { engineOptions } from '#lib/analyze/analyze.svelte.ts';
	import EngineCard from '#lib/analyze/EngineCard.svelte';
	import { backups } from '#lib/backup/backups.svelte.ts';
	import BackupsCard from '#lib/backup/BackupsCard.svelte';
	import RestoreDialog from '#lib/backup/RestoreDialog.svelte';
	import BoardCard from '#lib/board/BoardCard.svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import BackgroundCard from '#lib/jobs/BackgroundCard.svelte';
	import { help, report } from '#lib/help/help.svelte.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { data } from '#lib/library/data-file.svelte.ts';
	import DataCard from '#lib/library/DataCard.svelte';
	import MoveDialog from '#lib/library/MoveDialog.svelte';
	import { network } from '#lib/network/network.svelte.ts';
	import NetworkCard from '#lib/network/NetworkCard.svelte';
	import { profile } from '#lib/profile/profile.svelte.ts';
	import ProfileCard from '#lib/profile/ProfileCard.svelte';
	import SoundsCard from '#lib/sounds/SoundsCard.svelte';
	import { packs } from '#lib/puzzles/packs.svelte.ts';
	import PuzzlePacksCard from '#lib/puzzles/PuzzlePacksCard.svelte';
	import { planSettings } from '#lib/today/plan-settings.svelte.ts';
	import PlanCard from '#lib/today/PlanCard.svelte';
	import EraseCard from '#lib/your-data/EraseCard.svelte';
	import EraseDialog from '#lib/your-data/EraseDialog.svelte';
	import ExportCard from '#lib/your-data/ExportCard.svelte';
	import { yourData } from '#lib/your-data/your-data.svelte.ts';
	import NewsDialog from '#lib/updates/NewsDialog.svelte';
	import { allNews } from '#lib/updates/news.ts';
	import { updates } from '#lib/updates/updates.svelte.ts';
	import UpdatesCard from '#lib/updates/UpdatesCard.svelte';
	import type { SectionId } from './sections.ts';

	interface Props {
		section: SectionId;
	}

	let { section }: Props = $props();

	let now = $state(Date.now());
	let showsLicences = $state(false);
	let showsNews = $state(false);

	onMount(() => {
		if (section === 'profile') {
			void profile.load();
			void planSettings.load();
		}
		if (section === 'engine') void engineOptions.load();
		if (section === 'data') {
			void data.load();
			void backups.load();
			void packs.load();
		}
		if (section === 'about') void about.load();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(clock);
	});
</script>

{#if section === 'profile'}
	<ProfileCard profile={profile.current} error={profile.error} onname={profile.setName} onmark={profile.mark}>
		<AccountsSetting
			accounts={accounts.all}
			syncEveryHours={accounts.syncEveryHours}
			token={accounts.token}
			error={accounts.error}
			{now}
			offline={network.settings?.offline}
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
	<PlanCard settings={planSettings.current} error={planSettings.error} onchange={planSettings.change} />
{:else if section === 'display'}
	<DisplayCard />
{:else if section === 'board'}
	<BoardCard />
{:else if section === 'sounds'}
	<SoundsCard />
{:else if section === 'shortcuts'}
	<ShortcutsCard />
{:else if section === 'engine'}
	<EngineCard settings={engineOptions.settings} error={engineOptions.error} onchange={engineOptions.set} />
{:else if section === 'network'}
	{#if network.error}
		<p class="text-destructive" role="alert">{network.error}</p>
	{/if}
	{#if network.settings}
		{@const { offline, notifications, automaticReviews } = network.settings}
		<NetworkCard {offline} hosts={network.hosts} onoffline={network.setOffline} />
		<BackgroundCard
			activity={jobs.activity}
			{notifications}
			{automaticReviews}
			onjobs={jobs.show}
			onautomaticreviews={network.setAutomaticReviews}
			onnotifications={network.setNotifications}
		/>
	{/if}
{:else if section === 'data'}
	<DataCard
		file={data.file}
		error={data.error}
		onopen={data.openFolder}
		onmove={data.chooseFolder}
		onmoveback={data.offerFirstFolder}
	/>
	<MoveDialog
		folder={data.offered}
		from={data.file?.path}
		error={data.moveError}
		isMoving={data.isMoving}
		onmove={data.move}
		onclose={data.closeOffer}
	/>
	<BackupsCard
		made={backups.made}
		error={backups.error}
		isSaving={backups.isSaving}
		onsave={backups.save}
		onchoose={backups.choose}
		onlook={backups.look}
	/>
	<RestoreDialog
		backup={backups.offered}
		error={backups.restoreError}
		isRestoring={backups.isRestoring}
		onrestore={backups.restore}
		onclose={backups.close}
	/>
	<ExportCard exporting={yourData.exporting} error={yourData.exportError} onexport={yourData.export} />
	<PuzzlePacksCard
		installed={packs.installed}
		offers={packs.offers}
		jobs={jobs.all}
		lookError={packs.lookError}
		error={packs.error ?? jobs.error}
		{now}
		offline={network.settings?.offline}
		ondownload={packs.download}
		ondelete={packs.delete}
		onlook={packs.retry}
		onjob={jobs.change}
	/>
	<EraseCard onask={yourData.ask} />
	<EraseDialog
		open={yourData.isAsking}
		error={yourData.eraseError}
		tokenStays={yourData.tokenStays}
		isErasing={yourData.isErasing}
		onerase={yourData.erase}
		onclose={yourData.close}
	/>
{:else if section === 'about'}
	<AboutCard
		info={about.info}
		engine={about.engine}
		error={about.error}
		onsource={about.openSourceCode}
		onprivacy={() => help.show('privacy')}
		onreport={() => void report.open()}
		onlicences={() => {
			showsLicences = true;
			void about.loadLicences();
		}}
	/>
	{#if updates.state}
		<UpdatesCard
			state={updates.state}
			version={about.info?.version}
			error={updates.error}
			isRestarting={updates.isRestarting}
			onlook={updates.look}
			ondownload={updates.download}
			onrestart={updates.restart}
			onautomatic={updates.setAutomatic}
			onchannel={updates.setChannel}
			onpage={updates.openDownloadPage}
			onnews={() => (showsNews = true)}
		/>
	{/if}
	<NewsDialog news={showsNews ? allNews : null} onclose={() => (showsNews = false)} />
	<LicencesDialog bind:open={showsLicences} licences={about.licences} error={about.licencesError} />
{/if}
