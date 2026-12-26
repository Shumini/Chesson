<!--
	@component
	The jobs panel (FR-APP-07): what runs in the background, how far it is, and what can be done with it.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import * as Sheet from '#lib/components/ui/sheet/index.ts';
	import { formatSource } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { status, title, type Job } from './format.ts';
	import type { JobChange } from './jobs.svelte.ts';

	interface Props {
		open: boolean;
		jobs: Job[];
		/** The names of the accounts, by their ids. */
		accounts: ReadonlyMap<number, string>;
		error?: string | null;
		/** The time now. */
		now: number;
		/** The player has the app offline. */
		offline?: boolean;
		onchange: (job: Job, change: JobChange) => Promise<void> | void;
		/** Shows everything about a job that has ended. */
		ondetails: (job: Job) => void;
		onclose: () => void;
	}

	let {
		open,
		jobs,
		accounts,
		error = null,
		now,
		offline = false,
		onchange,
		ondetails,
		onclose
	}: Props = $props();

	let opener: Element | null = null;
	$effect.pre(() => {
		if (open) opener = document.activeElement;
	});

	let heading = $state<HTMLElement | null>(null);

	/** What the first button does. A job that is done has none. */
	const FIRST: Record<Job['state']['kind'], [JobChange, string] | null> = {
		queued: ['pause', m.jobs_pause()],
		running: ['pause', m.jobs_pause()],
		paused: ['resume', m.jobs_resume()],
		failed: ['resume', m.common_retry()],
		cancelled: ['resume', m.common_retry()],
		done: null
	};
	const kindOf = ({ work }: Job): string => {
		switch (work.kind) {
			case 'sync':
				return formatSource(work.site);
			case 'review':
				return m.screen_review();
			case 'download':
				return m.puzzles_title();
			case 'import':
				return m.jobs_import();
		}
	};
	const hasDetails = ({ work, state }: Job) =>
		(work.kind === 'import' || work.kind === 'sync') && (state.kind === 'done' || state.kind === 'failed');
	const isOver = ({ state }: Job) => ['done', 'failed', 'cancelled'].includes(state.kind);

	/** The button in the navigation that opened the panel goes once nothing runs. The focus then goes to the screen's link. */
	function returnFocus(event: Event) {
		if (opener?.isConnected && opener !== document.body) return;
		event.preventDefault();
		document.querySelector<HTMLElement>('nav a[aria-current]')?.focus();
	}

	async function remove(job: Job) {
		await onchange(job, 'remove');
		await tick();
		// Its button is gone, and the focus must not go with it.
		heading?.focus();
	}
</script>

<Sheet.Root bind:open={() => open, (value) => !value && onclose()}>
	<Sheet.Content onCloseAutoFocus={returnFocus}>
		<Sheet.Header>
			<Sheet.Title bind:ref={heading} tabindex={-1} class="outline-none">{m.jobs_title()}</Sheet.Title>
			<Sheet.Description>{m.jobs_about({ app: APP_NAME })}</Sheet.Description>
		</Sheet.Header>
		{#if error}
			<p class="px-4 text-destructive" role="alert">{error}</p>
		{/if}
		{#if jobs.length === 0}
			<p class="px-4">{m.jobs_none()}</p>
		{:else}
			<ScrollArea class="min-h-0 flex-1 border-t" viewportLabel={m.jobs_title()}>
				<ul class="divide-y">
					{#each jobs as job (job.id)}
						{@const { work, state, progress } = job}
						{@const name = title(job, work.kind === 'sync' ? accounts.get(work.account) : undefined)}
						{@const kind = kindOf(job)}
						{@const first = FIRST[state.kind]}
						{@const last = isOver(job) ? m.common_remove() : m.common_cancel()}
						<li class="grid gap-2 p-4">
							<div>
								<p class="wrap-anywhere">
									<span class="font-medium">{name}</span>
									<span class="text-muted-foreground">{kind}</span>
								</p>
								<p
									class={[
										'wrap-anywhere tabular-nums',
										state.kind === 'failed' ? 'text-destructive' : 'text-muted-foreground'
									]}
								>
									{status(job, now, offline)}
								</p>
							</div>
							{#if progress && (state.kind === 'running' || state.kind === 'paused')}
								<Progress
									aria-label={m.common_progress_of({ name })}
									max={progress.of}
									value={progress.done}
								/>
							{/if}
							<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
								{#if first}
									<Button
										variant="outline"
										size="xs"
										aria-label={m.jobs_button_for({ action: first[1], name, kind })}
										onclick={() => onchange(job, first[0])}
									>
										{first[1]}
									</Button>
								{/if}
								<Button
									variant="outline"
									size="xs"
									aria-label={m.jobs_button_for({ action: last, name, kind })}
									onclick={() => (isOver(job) ? remove(job) : onchange(job, 'cancel'))}
								>
									{last}
								</Button>
								{#if hasDetails(job)}
									<Button
										variant="ghost"
										size="xs"
										aria-label={m.jobs_details_of({ action: m.common_details(), name, kind })}
										onclick={() => ondetails(job)}
									>
										{m.common_details()}
									</Button>
								{/if}
							</div>
						</li>
					{/each}
				</ul>
			</ScrollArea>
		{/if}
	</Sheet.Content>
</Sheet.Root>
