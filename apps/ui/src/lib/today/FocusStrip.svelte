<!--
	@component
	Stands in the place of the navigation while the player is at a task of the day (UF-04): which one, how far they are,
	and the way out.
-->
<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { taskTitle, type Task } from './format.ts';

	interface Props {
		task: Task;
		/** Why the task can't be finished. */
		error?: string | null;
		onfinish: () => void;
		onexit: () => void;
	}

	let { task, error = null, onfinish, onexit }: Props = $props();

	const title = $derived(taskTitle(task));
</script>

<section
	aria-label={m.today_your_task()}
	data-slot="focus-strip"
	class="flex flex-wrap items-center gap-x-4 gap-y-1 border-b bg-card px-4 py-2 text-sm text-card-foreground"
>
	<div class="flex min-w-32 flex-1 flex-wrap items-center gap-x-4 gap-y-1">
		<p class="font-semibold wrap-anywhere">{title}</p>
		{#if task.amount > 1}
			<div class="flex min-w-32 flex-1 items-center gap-3">
				<div class="max-w-xs flex-1">
					<Progress max={task.amount} value={task.done} aria-label={m.common_progress_of({ name: title })} />
				</div>
				<p class="shrink-0 tabular-nums">{m.today_so_far({ done: task.done, count: task.amount })}</p>
			</div>
		{/if}
	</div>
	<div class="flex flex-wrap items-center gap-2 pointer-coarse:gap-3">
		<!-- Puzzles and runs end by themselves. Only the player knows when they have seen enough of a game. -->
		{#if task.kind.kind === 'review'}
			<Button variant="outline" onclick={onfinish}>{m.today_finish()}</Button>
		{/if}
		<Button variant="ghost" onclick={onexit}>
			<XIcon data-icon="inline-start" />
			{m.today_exit()}
		</Button>
	</div>
	{#if error}<p class="w-full text-destructive" role="alert">{error}</p>{/if}
</section>
