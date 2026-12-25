<!--
	@component
	How the player's rated puzzles went so far: the rating as a curve, and how many were solved (FR-TAC-02).
-->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import RatingChart from './RatingChart.svelte';
	import { percentSolved } from './themes.ts';
	import type { Progress } from './training.svelte.ts';

	interface Props {
		progress: Progress;
	}

	let { progress }: Props = $props();
</script>

<div class="grid gap-3">
	{#if progress.ratings.length > 1}
		<!-- Room for what the pointer reads off. -->
		<div class="pt-6"><RatingChart ratings={progress.ratings} /></div>
	{:else}
		<p class="text-muted-foreground">{m.training_chart_empty()}</p>
	{/if}
	{#if progress.attempts > 0}
		<p class="text-sm tabular-nums">
			{m.training_solved_of({
				solved: progress.solved,
				attempts: progress.attempts,
				percent: percentSolved(progress)
			})}
		</p>
	{/if}
</div>
