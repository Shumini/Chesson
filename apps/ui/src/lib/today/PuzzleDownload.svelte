<!--
	@component
	On a task that needs puzzles while there are none: how big the download is, and how far it got (UF-04 E1).
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import type { JobChangeDto as JobChange, JobDto_Serialize as Job } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { status } from '#lib/jobs/format.ts';
	import { formatBytes } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { firstPack, PACKS, type PackName, type PackOffer } from '#lib/puzzles/format.ts';

	interface Props {
		/** `null` until GitHub has answered. */
		offers: PackOffer[] | null;
		jobs: Job[];
		/** Why something didn't work. */
		error?: string | null;
		/** The time now. */
		time: number;
		/** The player has the app offline. */
		offline?: boolean;
		/** The task is the one to go on with. */
		isNext: boolean;
		ondownload: (pack: PackName) => void;
		/** Asks again what can be downloaded. */
		onlook: () => void;
		onjob: (job: Job, change: JobChange) => void;
	}

	let {
		offers,
		jobs,
		error = null,
		time,
		offline = false,
		isNext,
		ondownload,
		onlook,
		onjob
	}: Props = $props();

	const variant = $derived(isNext ? 'default' : 'outline');
	const pack = $derived(firstPack(offers, jobs));
	const job = $derived(pack?.job ?? null);
	const isFailed = $derived(job?.state.kind === 'failed');
</script>

<div class="grid w-full justify-items-start gap-2" data-slot="puzzle-download">
	{#if pack && job}
		{#if job.progress && !isFailed}
			<Progress
				aria-label={m.common_progress_of({ name: PACKS[pack.name] })}
				max={job.progress.of}
				value={job.progress.done}
			/>
		{/if}
		<p
			class={['wrap-anywhere tabular-nums', isFailed && 'text-destructive']}
			role={isFailed ? 'alert' : undefined}
		>
			{status(job, time, offline)}
		</p>
		{#if isFailed || job.state.kind === 'paused'}
			<Button {variant} size="lg" onclick={() => onjob(job, 'resume')}>
				{isFailed ? m.common_retry() : m.jobs_resume()}
			</Button>
		{/if}
	{:else if error}
		<p>{m.today_needs_puzzles()}</p>
		<p class="text-destructive" role="alert">{error}</p>
		<Button {variant} size="lg" onclick={onlook}>{m.common_retry()}</Button>
	{:else if pack?.offer}
		{@const { name, offer } = pack}
		<p>{m.today_needs_download({ size: formatBytes(offer.downloadBytes) })}</p>
		<Button {variant} size="lg" onclick={() => ondownload(name)}>{m.puzzles_download()}</Button>
	{:else}
		<p>{m.today_needs_puzzles()}</p>
		<p class="text-muted-foreground">
			{#if offline}
				{m.puzzles_offline()}
			{:else if offers === null}
				{m.puzzles_looking()}
			{:else}
				{m.puzzles_nothing_offered({ app: APP_NAME })}
			{/if}
		</p>
	{/if}
</div>
