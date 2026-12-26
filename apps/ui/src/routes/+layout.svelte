<script lang="ts">
	import '../app.css';
	import { BitsConfig } from 'bits-ui';
	import { ModeWatcher } from 'mode-watcher';
	import { onMount } from 'svelte';
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import AccountCenter from '#lib/accounts/AccountCenter.svelte';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import MenuBar from '#lib/actions/MenuBar.svelte';
	import { isMac } from '#lib/actions/keys.ts';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { backups } from '#lib/backup/backups.svelte.ts';
	import { recovery } from '#lib/backup/recovery.svelte.ts';
	import PreparingScreen from '#lib/backup/PreparingScreen.svelte';
	import RecoveryScreen from '#lib/backup/RecoveryScreen.svelte';
	import RestoreDialog from '#lib/backup/RestoreDialog.svelte';
	import { askFor, firstStart, type Answers } from '#lib/first-start/first-start.svelte.ts';
	import FirstStartScreen from '#lib/first-start/FirstStartScreen.svelte';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';
	import HelpCenter from '#lib/help/HelpCenter.svelte';
	import { help, report } from '#lib/help/help.svelte.ts';
	import { topicOf } from '#lib/help/topics.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import JobsCenter from '#lib/jobs/JobsCenter.svelte';
	import ImportCenter from '#lib/library/ImportCenter.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
	import Messages from '#lib/layout/Messages.svelte';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { getTextDirection } from '#lib/paraglide/runtime.js';
	import AppShell from '#lib/shell/AppShell.svelte';
	import ManyReviewsCenter from '#lib/review/ManyReviewsCenter.svelte';
	import { limitContextMenu } from '#lib/shell/context-menu.ts';
	import { destinationOf } from '#lib/shell/navigation.ts';
	import FocusStrip from '#lib/today/FocusStrip.svelte';
	import { finish, taskAt } from '#lib/today/open.ts';
	import { today } from '#lib/today/today.svelte.ts';
	import UpdateCenter from '#lib/updates/UpdateCenter.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Light or dark is mode-watcher's part, see `appearance.svelte.ts`.
	followContrastPreference();

	onMount(() => void network.load());
	onMount(() => {
		if (recovery.isPreparing) return void recovery.waitUntilReady();
		recovery.tell();
		void recovery.check();
	});
	// In development the menu has Inspect Element.
	onMount(() => (import.meta.env.DEV ? undefined : limitContextMenu()));

	/** The task of the day that the player is at, if it is on the screen. */
	const task = $derived(taskAt(page.url.pathname));
	const isAtTask = $derived(task !== null);
	$effect(() => {
		if (!isAtTask) return;
		void today.look(true);
		return () => void today.look(false);
	});

	afterNavigate(({ to }) => {
		const destination = to && destinationOf(to.url.pathname);
		// The next start doesn't know about the task any more, but Today does. Before the library is there, nothing is known.
		if (destination && !recovery.isPreparing) remembered.screen = task ? '/' : destination.href;
	});

	/** The first plan comes next, whatever screen this computer remembers. */
	async function begin(answers: Answers): Promise<string | null> {
		const problem = await firstStart.finish(answers);
		if (problem === null && page.url.pathname !== '/') await goto('/');
		return problem;
	}

	/** Without a library there is nothing to import into and no work to show. */
	const isWaiting = () => recovery.isPreparing || recovery.problem !== null;
	offerActions({
		'import-games': { run: imports.begin, disabled: isWaiting },
		'add-account': { run: () => (accounts.window = { kind: 'add' }), disabled: isWaiting },
		'sync-accounts': { run: accounts.syncAll, disabled: () => isWaiting() || !accounts.all?.length },
		'show-jobs': { run: jobs.show, disabled: isWaiting }
	});
</script>

<!-- The head script only helps server-rendered pages; this is a client-only SPA under a strict CSP. -->
<ModeWatcher disableHeadScriptInjection />
{#snippet strip()}
	{#if task}
		<FocusStrip {task} error={today.error} onfinish={() => void finish()} onexit={() => void goto('/')} />
	{/if}
{/snippet}

<!-- Menus and scroll bars don't read the page's direction. -->
<BitsConfig dir={getTextDirection()}>
	<Messages />
	{#if isMac()}<MenuBar />{/if}
	<HelpCenter path={page.url.pathname} />

	{#if recovery.isPreparing}
		<PreparingScreen />
	{:else if recovery.problem}
		<RecoveryScreen
			problem={recovery.problem}
			error={recovery.error ?? backups.error}
			isRescuing={recovery.isRescuing}
			rescued={recovery.rescued}
			isStarting={recovery.isStarting}
			onlook={backups.look}
			onchoose={backups.choose}
			onretry={recovery.retry}
			onrescue={recovery.rescue}
			onempty={recovery.startEmpty}
			onreport={() => void report.open()}
		/>
		<RestoreDialog
			backup={backups.offered}
			error={backups.restoreError}
			movedTo={recovery.problem.movedTo}
			isRestoring={backups.isRestoring}
			onrestore={backups.restore}
			onclose={backups.close}
		/>
	{:else}
		<ImportCenter />
		<AccountCenter />
		<JobsCenter />
		<ManyReviewsCenter />

		{#if firstStart.isOpen}
			<FirstStartScreen onask={askFor} onfinish={begin} />
		{:else}
			<UpdateCenter />
			<ActionCenter navigate={(href) => void goto(href)} />

			<AppShell
				path={page.url.pathname}
				activity={jobs.activity}
				percentDone={jobs.percentDone}
				offline={network.settings?.offline}
				onjobs={jobs.show}
				onhelp={() => help.show(topicOf(page.url.pathname))}
				strip={task ? strip : undefined}
			>
				{@render children()}
			</AppShell>
		{/if}
	{/if}
</BitsConfig>
