<!--
	@component
	How a task went, right after it is finished (UF-04): the score, the time and what it did to the puzzle rating, and the
	way on to the next one.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { changeText, timeText } from '#lib/training/format.ts';
	import { accuracyIn, taskTitle, type Plan, type Task } from './format.ts';

	interface Props {
		task: Task;
		plan: Plan;
		/** The one that comes next, unless there is none that can begin. */
		next: Task | null;
		/** Why the next one can't begin. */
		error?: string | null;
		onnext: (task: Task) => void;
		onback: () => void;
	}

	let { task, plan, next, error = null, onnext, onback }: Props = $props();

	let heading = $state<HTMLElement>();
	// A screen reader begins here.
	onMount(() => heading?.focus({ preventScroll: true }));

	const { kind } = $derived(task);
	const accuracy = $derived(kind.kind === 'review' && kind.game ? accuracyIn(kind.game) : null);
	const isDayDone = $derived(plan.tasks.every(({ isFinished }) => isFinished));
	const done = $derived(plan.tasks.filter(({ isFinished }) => isFinished).length);
</script>

{#snippet figure(name: string, value: string | number)}
	<div class="grid min-w-32 flex-1 rounded-lg bg-card px-4 py-3 shadow-2">
		<dt class="text-sm">{name}</dt>
		<dd class="text-2xl font-bold tabular-nums">{value}</dd>
	</div>
{/snippet}

<main
	data-slot="task-done"
	class="flex size-full flex-col items-center justify-center-safe gap-6 overflow-y-auto p-6 text-center"
>
	<div class="grid justify-items-center gap-2">
		<CircleCheckIcon class="size-12 text-primary-ink" aria-hidden="true" />
		<h1 bind:this={heading} tabindex="-1" class="text-2xl font-bold outline-none">{m.today_result()}</h1>
		<p class="text-muted-foreground">{taskTitle(task)}</p>
	</div>

	<dl class="flex w-full max-w-xl flex-wrap gap-3" data-slot="task-result">
		{#if kind.kind === 'rush'}
			{@render figure(m.today_result_solved(), task.solved)}
		{:else if kind.kind !== 'review'}
			{@render figure(
				m.today_result_solved(),
				m.today_result_of({ solved: task.solved, count: task.amount })
			)}
		{:else if accuracy !== null}
			{@render figure(m.today_result_accuracy(), m.review_accuracy_of({ percent: accuracy }))}
		{/if}
		{@render figure(m.today_result_time(), timeText(task.seconds))}
		{#if task.ratingChange !== null}
			{@render figure(m.today_result_rating(), changeText(task.ratingChange))}
		{/if}
	</dl>

	<div class="grid justify-items-center gap-1">
		{#if isDayDone}
			<p>{m.today_all_done()}</p>
			<p class="text-sm text-muted-foreground">{m.today_days_done({ days: plan.daysDone })}</p>
		{:else}
			<p class="tabular-nums">{m.today_so_far({ done, count: plan.tasks.length })}</p>
		{/if}
		{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
	</div>

	<div class="flex flex-wrap justify-center gap-2 pointer-coarse:gap-3">
		{#if next}
			<Button size="lg" onclick={() => onnext(next)}>{m.today_next()}</Button>
		{/if}
		<Button size="lg" variant={next ? 'outline' : 'default'} onclick={onback}>{m.today_back()}</Button>
	</div>
</main>
