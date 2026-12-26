<!--
	@component
	The player's own mistakes as puzzles on the Train screen (UF-06): each from one of their games, with what they played
	there and what was wrong with it once they have found the better move.
-->
<script lang="ts">
	import Sentence from '#lib/chess/Sentence.svelte';
	import { inSentence } from '#lib/chess/sentence.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import type { Game } from '#lib/library/games.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { gameText, lessonText } from './format.ts';
	import type { InTask } from './mode.svelte.ts';
	import type { Mistakes } from './mistakes.svelte.ts';
	import SolverScreen from './SolverScreen.svelte';

	interface Props {
		mistakes: Mistakes;
		/** They belong to a task of the day. */
		inTask?: InTask | null;
		/** Goes on with the position on the Analyze screen. */
		onanalyse: () => void;
		/** Shows the mistake, which is this half-move, in the review of its game. */
		onreview: (game: Game, ply: number) => void;
	}

	let { mistakes, inTask = null, onanalyse, onreview }: Props = $props();

	const counts = $derived(mistakes.state);
	const mistake = $derived(counts?.mistake ?? null);
	const lesson = $derived(mistake?.lesson ?? null);
</script>

<SolverScreen
	solver={mistakes}
	now="mistakes"
	{inTask}
	task={m.mistakes_task()}
	{onanalyse}
	origin={mistake ? gameText(mistake.game) : undefined}
	counted={lesson ? lessonText(lesson, sanToSpeech) : ''}
>
	{#snippet aside()}
		{#if counts}
			<p class="text-sm text-muted-foreground tabular-nums">
				{m.mistakes_solved_of({ solved: counts.solved, count: counts.puzzles })}
			</p>
		{/if}
	{/snippet}

	{#snippet about()}
		{#if lesson}
			<p class="text-sm" data-slot="lesson"><Sentence text={lessonText(lesson, inSentence)} /></p>
		{/if}
		{#if counts && counts.solved === counts.puzzles}
			<p class="text-sm text-muted-foreground">{m.mistakes_all_solved()}</p>
		{/if}
	{/snippet}

	{#snippet source()}
		<Button variant="ghost" onclick={() => mistake && onreview(mistake.game, mistake.ply)}>
			{m.mistakes_show_in_review()}
		</Button>
	{/snippet}
</SolverScreen>
