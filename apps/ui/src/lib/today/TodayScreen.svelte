<!--
	@component
	The plan of the day (UF-04): how much of it is done, its tasks with the one to go on with in front of the others, and
	the player's latest game and the puzzle of the day. In a wide window they stand beside the tasks, otherwise under them,
	or the game above them if it was played today.
-->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import CalendarCheckIcon from '@lucide/svelte/icons/calendar-check';
	import type { JobChangeDto as JobChange, JobDto_Serialize as Job } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import type { Game } from '#lib/library/games.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PackName, PackOffer } from '#lib/puzzles/format.ts';
	import { dayName, type LatestGame, type Plan, type Task } from './format.ts';
	import DailyPuzzle from './DailyPuzzle.svelte';
	import LatestGameCard from './LatestGame.svelte';
	import PuzzleDownload from './PuzzleDownload.svelte';
	import TaskCard from './TaskCard.svelte';

	interface Props {
		plan: Plan;
		latest: LatestGame | null;
		/** Why something didn't work. */
		error?: string | null;
		/** What puzzles there are to download, for a plan that needs them. */
		offers: PackOffer[] | null;
		jobs: Job[];
		downloadError?: string | null;
		/** The time now. */
		time: number;
		/** The player has the app offline. */
		offline?: boolean;
		onstart: (task: Task) => void;
		onreplace: (task: Task) => Promise<void>;
		onopen: (game: Game) => void;
		/** Goes to the puzzle of the day. */
		ondaily: () => void;
		/** Opens the ways to add games. */
		onaddgames: () => void;
		ondownload: (pack: PackName) => void;
		/** Asks again what can be downloaded. */
		onlook: () => void;
		onjob: (job: Job, change: JobChange) => void;
	}

	let {
		plan,
		latest,
		error = null,
		offers,
		jobs,
		downloadError = null,
		time,
		offline = false,
		onstart,
		onreplace,
		onopen,
		ondaily,
		onaddgames,
		ondownload,
		onlook,
		onjob
	}: Props = $props();

	/** From this width on, in rem, the latest game has room beside the tasks. */
	const BESIDE = 64;

	let width = $state(0);
	let rem = $state(0);

	const done = $derived(plan.tasks.filter(({ isFinished }) => isFinished).length);
	const isDone = $derived(done === plan.tasks.length);
	const open = $derived(plan.tasks.filter(({ isFinished }) => !isFinished));
	/** One that can begin comes before one that waits for its puzzles. */
	const next = $derived(open.find(({ needsPuzzles }) => !needsPuzzles) ?? open[0]);
	/** The download stands on one of the tasks that need it. */
	const waiting = $derived(open.find(({ needsPuzzles }) => needsPuzzles));
	const isBeside = $derived(rem > 0 && width >= BESIDE * rem);
	let heading = $state<HTMLElement>();
	let list = $state<HTMLElement>();
	// A screen reader begins here, also after the result of a task.
	onMount(() => heading?.focus({ preventScroll: true }));

	/** The button for it goes with the last task that can be replaced, so the focus moves on to the new one. */
	async function replace(task: Task, place: number) {
		await onreplace(task);
		await tick();
		if (document.activeElement === document.body) list?.children[place]?.querySelector('h3')?.focus();
	}

	const isGameFirst = $derived(!isBeside && latest?.game.playedOn === plan.day);
</script>

{#snippet game()}
	{#if latest}
		{@const { game } = latest}
		<LatestGameCard {latest} onopen={() => onopen(game)} />
	{:else}
		<section class="grid gap-3 rounded-lg bg-card p-4 text-sm text-card-foreground shadow-2">
			{#if plan.isPlayerUnknown}
				<p>{m.today_whose()}</p>
				<Button variant="outline" class="justify-self-start" href="/settings/profile">
					{m.mistakes_open_profile()}
				</Button>
			{:else}
				<p>{m.today_add_games()}</p>
				<Button variant="outline" class="justify-self-start" onclick={onaddgames}>
					{m.today_add_games_button()}
				</Button>
			{/if}
		</section>
	{/if}
{/snippet}

<main
	data-slot="today"
	class="relative size-full overflow-y-auto p-4 @container sm:p-6"
	bind:clientWidth={width}
>
	<div class="invisible absolute w-4" bind:clientWidth={rem}></div>
	<div
		class={['mx-auto grid gap-6', isBeside ? 'w-fit grid-cols-today items-start' : 'max-w-tasks grid-cols-1']}
	>
		<div class="grid min-w-0 grid-cols-1 gap-6">
			<header class="grid gap-3">
				<div class="flex flex-wrap items-baseline gap-x-3">
					<h1 bind:this={heading} tabindex="-1" class="text-2xl font-bold outline-none">
						{m.screen_today()}
					</h1>
					<p class="text-sm text-muted-foreground">{dayName(plan.day)}</p>
				</div>
				<div class="grid gap-2 text-sm">
					<Progress max={plan.tasks.length} value={done} aria-label={m.today_progress_label()} />
					<div class="flex flex-wrap items-center justify-between gap-x-4">
						<p class="tabular-nums" role="status">
							{isDone
								? m.today_all_done()
								: m.today_progress({ done, count: plan.tasks.length, minutes: plan.minutes })}
						</p>
						<Button variant="link" class="min-h-7 px-0" href="/settings/profile">
							{m.today_change_plan()}
						</Button>
					</div>
				</div>
				{#if error}<p class="text-sm text-destructive" role="alert">{error}</p>{/if}
			</header>

			{#if isGameFirst}{@render game()}{/if}

			<section aria-labelledby="today-tasks">
				<h2 id="today-tasks" class="sr-only">{m.today_tasks()}</h2>
				<ul bind:this={list} class="grid grid-cols-1 gap-4">
					{#each plan.tasks as task, i (task.id)}
						<li>
							<TaskCard
								{task}
								isNext={task === next}
								onstart={() => onstart(task)}
								onreplace={plan.canReplace ? () => void replace(task, i) : undefined}
								missing={task.needsPuzzles ? (task === waiting ? download : needed) : undefined}
							/>
						</li>
					{/each}
				</ul>
			</section>
		</div>

		<div class="grid min-w-0 grid-cols-1 gap-6">
			{#if !isGameFirst}{@render game()}{/if}
			{#if plan.daily}<DailyPuzzle puzzle={plan.daily} onsolve={ondaily} />{/if}
			{#if plan.daysDone > 0}
				<p class="flex items-center gap-2 text-sm text-muted-foreground" data-slot="days-done">
					<CalendarCheckIcon class="size-5 shrink-0 text-tab-today" aria-hidden="true" />
					{m.today_days_done({ days: plan.daysDone })}
				</p>
			{/if}
		</div>
	</div>
</main>

{#snippet download()}
	<PuzzleDownload
		{offers}
		{jobs}
		error={downloadError}
		{time}
		{offline}
		isNext={waiting === next}
		{ondownload}
		{onlook}
		{onjob}
	/>
{/snippet}

{#snippet needed()}
	<p>{m.today_needs_puzzles()}</p>
{/snippet}
