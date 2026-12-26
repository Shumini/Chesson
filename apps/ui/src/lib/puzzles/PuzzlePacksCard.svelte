<!--
	@component
	The puzzle packs on the Settings screen (FR-DAT-01, FR-DAT-02): what is on this computer, what can be downloaded and
	how big it is.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { JobChangeDto as JobChange, JobDto_Serialize as Job } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { status } from '#lib/jobs/format.ts';
	import { formatDate } from '#lib/library/format.ts';
	import { formatBytes } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { PACKS, packsOf, type InstalledPack, type PackName, type PackOffer } from './format.ts';

	interface Props {
		/** `null` until they are read. */
		installed: InstalledPack[] | null;
		/** `null` until GitHub has answered. */
		offers: PackOffer[] | null;
		jobs: Job[];
		/** Why GitHub couldn't be asked. */
		lookError?: string | null;
		/** Why something else didn't work. */
		error?: string | null;
		/** The time now. */
		now: number;
		/** The player has the app offline. */
		offline?: boolean;
		ondownload: (pack: PackName) => Promise<void> | void;
		ondelete: (pack: PackName) => Promise<void> | void;
		/** Asks again what can be downloaded. */
		onlook: () => void;
		onjob: (job: Job, change: JobChange) => Promise<void> | void;
	}

	let {
		installed,
		offers,
		jobs,
		lookError = null,
		error = null,
		now,
		offline = false,
		ondownload,
		ondelete,
		onlook,
		onjob
	}: Props = $props();

	const packs = $derived(packsOf(installed ?? [], offers ?? [], jobs));

	let heading = $state<HTMLElement | null>(null);

	/** The button that was pressed makes way for another, and the focus must not go with it. */
	async function press(event: MouseEvent, act: () => Promise<void> | void) {
		const row = (event.currentTarget as HTMLElement).closest('li');
		await act();
		await tick();
		if (document.activeElement !== document.body) return;
		(row?.querySelector('button') ?? heading)?.focus();
	}
</script>

{#snippet button(
	pack: PackName,
	action: string,
	act: () => Promise<void> | void,
	variant: 'outline' | 'ghost' = 'outline'
)}
	<Button
		{variant}
		size="xs"
		aria-label={m.puzzles_button_for({ action, pack: PACKS[pack] })}
		onclick={(event) => void press(event, act)}
	>
		{action}
	</Button>
{/snippet}

<Card.Root>
	<Card.Header>
		<Card.Title bind:ref={heading} tabindex={-1} class="text-xl outline-none">
			<h2>{m.puzzles_title()}</h2>
		</Card.Title>
		<Card.Description>{m.puzzles_about()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if packs.length > 0}
			<ul class="divide-y rounded-sm border" aria-label={m.puzzles_title()}>
				{#each packs as { name, installed, offer, job } (name)}
					{@const puzzles = installed ?? offer}
					<li class="flex flex-wrap items-start justify-end gap-2 px-3 py-2 compact:py-1">
						<div class="grid min-w-0 flex-1 basis-1/2 gap-1">
							<p class="wrap-anywhere">
								<span class="font-medium">{PACKS[name]}</span>
								{#if puzzles}
									<span class="text-muted-foreground tabular-nums">
										{m.puzzles_count({ count: puzzles.puzzles })}
									</span>
								{/if}
							</p>
							{#if installed}
								<p class="text-muted-foreground tabular-nums">
									{m.puzzles_installed({
										date: formatDate(installed.version),
										size: formatBytes(installed.bytes)
									})}
								</p>
							{/if}
							{#if job}
								<p
									class={[
										'wrap-anywhere tabular-nums',
										job.state.kind === 'failed' ? 'text-destructive' : 'text-muted-foreground'
									]}
								>
									{status(job, now, offline)}
								</p>
								{#if job.progress && job.state.kind !== 'failed'}
									<Progress
										aria-label={m.common_progress_of({ name: PACKS[name] })}
										max={job.progress.of}
										value={job.progress.done}
									/>
								{/if}
							{:else if offer}
								<p class="text-muted-foreground tabular-nums">
									{#if installed}
										{m.puzzles_newer({
											date: formatDate(offer.version),
											download: formatBytes(offer.downloadBytes)
										})}
									{:else}
										{m.puzzles_sizes({
											download: formatBytes(offer.downloadBytes),
											size: formatBytes(offer.bytes)
										})}
									{/if}
								</p>
							{/if}
						</div>
						<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
							{#if job}
								{#if job.state.kind === 'paused'}
									{@render button(name, m.jobs_resume(), () => onjob(job, 'resume'))}
								{:else if job.state.kind === 'failed'}
									{@render button(name, m.common_retry(), () => onjob(job, 'resume'))}
								{/if}
								{@render button(name, m.common_cancel(), () => onjob(job, 'cancel'))}
							{:else}
								{#if offer}
									{@render button(name, installed ? m.puzzles_update() : m.puzzles_download(), () =>
										ondownload(name)
									)}
								{/if}
								{#if installed}
									{@render button(name, m.puzzles_delete(), () => ondelete(name), 'ghost')}
								{/if}
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{/if}
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if lookError}
			<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
				<p class="me-auto text-destructive" role="alert">{lookError}</p>
				<Button variant="outline" size="xs" onclick={onlook}>{m.common_retry()}</Button>
			</div>
		{:else if offers === null || packs.length === 0}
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
	</Card.Content>
</Card.Root>
