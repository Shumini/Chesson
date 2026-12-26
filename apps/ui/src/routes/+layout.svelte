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
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';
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
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Light or dark is mode-watcher's part, see `appearance.svelte.ts`.
	followContrastPreference();

	onMount(() => void network.load());
	// In development the menu has Inspect Element.
	onMount(() => (import.meta.env.DEV ? undefined : limitContextMenu()));

	afterNavigate(({ to }) => {
		const destination = to && destinationOf(to.url.pathname);
		if (destination) remembered.screen = destination.href;
	});

	offerActions({
		'import-games': { run: imports.begin },
		'add-account': { run: () => (accounts.window = { kind: 'add' }) },
		'sync-accounts': { run: accounts.syncAll, disabled: () => !accounts.all?.length },
		'show-jobs': { run: jobs.show }
	});
</script>

<!-- The head script only helps server-rendered pages; this is a client-only SPA under a strict CSP. -->
<ModeWatcher disableHeadScriptInjection />
<!-- Menus and scroll bars don't read the page's direction. -->
<BitsConfig dir={getTextDirection()}>
	<Messages />
	<ImportCenter />
	<AccountCenter />
	<JobsCenter />
	<ManyReviewsCenter />
	<ActionCenter navigate={(href) => void goto(href)} />

	<AppShell
		path={page.url.pathname}
		activity={jobs.activity}
		percentDone={jobs.percentDone}
		offline={network.settings?.offline}
		onjobs={jobs.show}
	>
		{@render children()}
	</AppShell>
</BitsConfig>
