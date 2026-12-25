<!--
	@component
	Train without a puzzle pack: what will be here, and the download with its size (FR-APP-06, FR-DAT-02, UF-05 E1).
-->
<script lang="ts">
	import type { JobChangeDto as JobChange, JobDto_Serialize as Job } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { status } from '#lib/jobs/format.ts';
	import { formatBytes } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { PACKS, packsOf, type PackName, type PackOffer } from '#lib/puzzles/format.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import { MODES, type Mode } from './mode.svelte.ts';
	import ModeHeading from './ModeHeading.svelte';

	interface Props {
		/** What needs the pack. */
		now: Mode;
		/** `null` until GitHub has answered. */
		offers: PackOffer[] | null;
		jobs: Job[];
		/** Why something didn't work. */
		error?: string | null;
		/** The time now. */
		time: number;
		/** The player has the app offline. */
		offline?: boolean;
		ondownload: (pack: PackName) => void;
		/** Asks again what can be downloaded. */
		onlook: () => void;
		onjob: (job: Job, change: JobChange) => void;
	}

	let { now, offers, jobs, error = null, time, offline = false, ondownload, onlook, onjob }: Props = $props();

	/** The one that is on its way, or else the small one. The other can be had in Settings. */
	const pack = $derived.by(() => {
		const packs = packsOf([], offers ?? [], jobs);
		return packs.find(({ job }) => job) ?? packs[0];
	});
</script>

<EmptyScreen title={MODES[now]} text={m.training_no_puzzles()} pieces>
	{#snippet heading()}<ModeHeading {now} />{/snippet}
	{#snippet actions()}
		<div class="grid w-full max-w-md justify-items-center gap-3">
			{#if pack?.job}
				{@const { job } = pack}
				{@const isFailed = job.state.kind === 'failed'}
				{#if job.progress && !isFailed}
					<Progress
						aria-label={m.common_progress_of({ name: PACKS[pack.name] })}
						max={job.progress.of}
						value={job.progress.done}
					/>
				{/if}
				<p
					class={['wrap-anywhere tabular-nums', isFailed ? 'text-destructive' : 'text-muted-foreground']}
					role={isFailed ? 'alert' : undefined}
				>
					{status(job, time, offline)}
				</p>
				<div class="flex flex-wrap justify-center gap-2 pointer-coarse:gap-3">
					{#if isFailed || job.state.kind === 'paused'}
						<Button size="lg" onclick={() => onjob(job, 'resume')}>
							{isFailed ? m.common_retry() : m.jobs_resume()}
						</Button>
					{/if}
					<Button variant="outline" size="lg" onclick={() => onjob(job, 'cancel')}>
						{m.common_cancel()}
					</Button>
				</div>
			{:else if error}
				<p class="text-destructive" role="alert">{error}</p>
				<Button size="lg" onclick={onlook}>{m.common_retry()}</Button>
			{:else if pack?.offer}
				{@const { name, offer } = pack}
				<Button size="lg" onclick={() => ondownload(name)}>
					{m.training_download({ size: formatBytes(offer.downloadBytes) })}
				</Button>
				<p class="text-sm text-muted-foreground tabular-nums">{m.puzzles_count({ count: offer.puzzles })}</p>
			{:else}
				<p class="text-muted-foreground">
					{#if offline}
						{m.puzzles_offline()}
					{:else if offers === null}
						{m.puzzles_looking()}
					{:else}
						{m.puzzles_nothing_offered()}
					{/if}
				</p>
			{/if}
		</div>
	{/snippet}
</EmptyScreen>
