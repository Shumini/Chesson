<!--
	@component
	The jobs panel (FR-APP-07): what runs in the background, how far it is, and what can be done with it.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import * as Sheet from '#lib/components/ui/sheet/index.ts';
	import { formatSource } from '#lib/library/format.ts';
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
		onchange: (job: Job, change: JobChange) => Promise<void> | void;
		/** Shows everything about a job that has ended. */
		ondetails: (job: Job) => void;
		onclose: () => void;
	}

	let { open, jobs, accounts, error = null, now, onchange, ondetails, onclose }: Props = $props();

	let opener: Element | null = null;
	$effect.pre(() => {
		if (open) opener = document.activeElement;
	});

	let heading = $state<HTMLElement | null>(null);

	/** What the first button does. A job that is done has none. */
	const FIRST: Record<Job['state']['kind'], [JobChange, string] | null> = {
		queued: ['pause', 'Pause'],
		running: ['pause', 'Pause'],
		paused: ['resume', 'Resume'],
		failed: ['resume', 'Retry'],
		cancelled: ['resume', 'Retry'],
		done: null
	};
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
			<Sheet.Title bind:ref={heading} tabindex={-1} class="outline-none">Jobs</Sheet.Title>
			<Sheet.Description>What Chesson does in the background. It goes on after a restart.</Sheet.Description>
		</Sheet.Header>
		{#if error}
			<p class="px-4 text-destructive" role="alert">{error}</p>
		{/if}
		{#if jobs.length === 0}
			<p class="px-4">Nothing is running. Imports and new games from your accounts show up here.</p>
		{:else}
			<ScrollArea class="min-h-0 flex-1 border-t" viewportLabel="Jobs">
				<ul class="divide-y">
					{#each jobs as job (job.id)}
						{@const { work, state, progress } = job}
						{@const name = title(job, work.kind === 'sync' ? accounts.get(work.account) : undefined)}
						{@const kind = work.kind === 'sync' ? formatSource(work.site) : 'Import'}
						{@const first = FIRST[state.kind]}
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
									{status(job, now)}
								</p>
							</div>
							{#if progress && (state.kind === 'running' || state.kind === 'paused')}
								<Progress aria-label="Progress of {name}" max={progress.of} value={progress.done} />
							{/if}
							<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
								{#if first}
									<Button variant="outline" size="xs" onclick={() => onchange(job, first[0])}>
										{first[1]}<span class="sr-only">&nbsp;{name}, {kind}</span>
									</Button>
								{/if}
								<Button
									variant="outline"
									size="xs"
									onclick={() => (isOver(job) ? remove(job) : onchange(job, 'cancel'))}
								>
									{isOver(job) ? 'Remove' : 'Cancel'}<span class="sr-only">&nbsp;{name}, {kind}</span>
								</Button>
								{#if state.kind === 'done' || state.kind === 'failed'}
									<Button variant="ghost" size="xs" onclick={() => ondetails(job)}>
										Details<span class="sr-only">&nbsp;of {name}, {kind}</span>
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
