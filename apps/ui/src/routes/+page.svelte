<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { gameList } from '#lib/library/games.svelte.ts';
	import { imports } from '#lib/library/import.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { packs } from '#lib/puzzles/packs.svelte.ts';
	import { openFromList } from '#lib/review/open.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { begin, solveDaily } from '#lib/today/open.ts';
	import TaskDone from '#lib/today/TaskDone.svelte';
	import { today } from '#lib/today/today.svelte.ts';
	import TodayScreen from '#lib/today/TodayScreen.svelte';

	/** The longest time that a timer can wait. */
	const LONGEST_MS = 2 ** 31 - 1;

	let now = $state(Date.now());

	onMount(() => {
		// Who comes here goes away from their task.
		void today.leave();
		const clock = setInterval(() => (now = Date.now()), 1000);
		return () => {
			clearInterval(clock);
			today.closeResult();
		};
	});

	/** How many packs there are. Without one, some tasks can't begin. */
	const installed = $derived(packs.installed?.length);
	$effect(() => {
		void [gameList.revision, installed];
		untrack(() => void today.read());
	});

	const endsAt = $derived(today.plan?.endsAt);
	$effect(() => {
		if (endsAt === undefined) return;
		// The next day has a plan of its own.
		const left = Math.min(Math.max(endsAt - Date.now(), 0) + 1000, LONGEST_MS);
		const timer = setTimeout(() => void today.read(), left);
		return () => clearTimeout(timer);
	});

	const needsPack = $derived(today.plan?.tasks.some(({ needsPuzzles }) => needsPuzzles) ?? false);
	$effect(() => {
		if (needsPack) untrack(() => void packs.load());
	});

	/** Tries again, whatever didn't work. */
	function look() {
		jobs.error = null;
		void packs.retry();
	}

	/** A timer stands still while the computer sleeps. */
	function onVisible() {
		if (document.visibilityState === 'visible') void today.read();
	}
</script>

<svelte:window onfocus={onVisible} />
<svelte:document onvisibilitychange={onVisible} />
<svelte:head>
	<title>{m.common_page_title({ app: APP_NAME, page: m.screen_today() })}</title>
</svelte:head>

{#if today.plan && today.result}
	<TaskDone
		task={today.result}
		plan={today.plan}
		next={today.next}
		error={today.error}
		onnext={(task) => void begin(task)}
		onback={today.closeResult}
	/>
{:else if today.plan}
	<TodayScreen
		plan={today.plan}
		latest={today.latest}
		error={today.error}
		offers={packs.offers}
		jobs={jobs.all}
		downloadError={packs.error ?? jobs.error ?? packs.lookError}
		time={now}
		offline={network.settings?.offline}
		onstart={(task) => void begin(task)}
		onreplace={(task) => today.replace(task.id)}
		ondaily={() => void solveDaily()}
		onopen={(game) => void openFromList(game)}
		onaddgames={imports.begin}
		ondownload={(pack) => void packs.download(pack)}
		onlook={look}
		onjob={(job, change) => void jobs.change(job, change)}
	/>
{:else if today.error !== null}
	<EmptyScreen title={m.today_unreadable()} text={today.error}>
		{#snippet actions()}
			<Button size="lg" onclick={today.read}>{m.games_try_again()}</Button>
		{/snippet}
	</EmptyScreen>
{/if}
