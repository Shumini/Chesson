<!--
	@component
	A task of the day: what there is to do, how long it takes, why it was chosen (FR-TOD-02), and how far the player is.
-->
<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import type { Snippet } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { reasonText, taskTitle, type Task } from './format.ts';

	interface Props {
		task: Task;
		/** The one to go on with. Its button is the only green one. */
		isNext: boolean;
		onstart: () => void;
		/** Takes another task for it. Left out once that was done today. */
		onreplace?: (() => void) | undefined;
		/** Stands in the place of the button, if the task can't begin yet. */
		missing?: Snippet | undefined;
	}

	let { task, isNext, onstart, onreplace, missing }: Props = $props();

	const id = $props.id();
	const title = $derived(taskTitle(task));
	const isBegun = $derived(task.done > 0);
	const action = $derived(isBegun ? m.today_go_on() : m.today_start());
</script>

<article
	aria-labelledby="{id}-title"
	data-slot="task-card"
	class="grid grid-cols-1 gap-3 rounded-lg bg-card p-4 text-sm text-card-foreground shadow-2 @xl:p-6 compact:gap-2 compact:@xl:p-4"
>
	<div class="grid gap-1">
		<div class="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
			<h3
				id="{id}-title"
				tabindex="-1"
				class="min-w-32 flex-1 text-base font-semibold wrap-break-word outline-none"
			>
				{title}
			</h3>
			<p class="shrink-0 rounded-sm bg-muted px-2 tabular-nums">
				{m.today_minutes({ minutes: task.minutes })}
			</p>
		</div>
		{#if task.reason}<p class="text-muted-foreground">{reasonText(task.reason)}</p>{/if}
	</div>

	{#if task.isFinished}
		<p class="flex items-center gap-2 font-medium">
			<CircleCheckIcon class="size-5 text-primary-ink" aria-hidden="true" />
			{m.common_done()}
		</p>
	{:else}
		{#if isBegun}
			<div class="grid gap-1">
				<Progress max={task.amount} value={task.done} aria-label={m.common_progress_of({ name: title })} />
				<p class="tabular-nums">{m.today_so_far({ done: task.done, count: task.amount })}</p>
			</div>
		{/if}
		<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 pointer-coarse:gap-y-3">
			{#if missing}
				{@render missing()}
			{:else}
				<Button
					variant={isNext ? 'default' : 'outline'}
					size="lg"
					class="w-full @xl:w-auto"
					aria-label={m.today_action_for({ action, task: title })}
					onclick={onstart}
				>
					{action}
				</Button>
			{/if}
			{#if onreplace}
				<Button
					variant="ghost"
					class="ms-auto -me-3 text-muted-foreground"
					title={m.today_replace_help()}
					aria-label={m.today_action_for({ action: m.today_replace(), task: title })}
					onclick={onreplace}
				>
					<RefreshCwIcon data-icon="inline-start" />
					{m.today_replace()}
				</Button>
			{/if}
		</div>
	{/if}
</article>
