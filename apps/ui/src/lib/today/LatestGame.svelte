<!--
	@component
	The player's newest game (FR-TOD-07): how it ended, how accurate they were, and the move that decided it, on a small
	board.
-->
<script lang="ts">
	import Chessboard from '#lib/board/Chessboard.svelte';
	import San from '#lib/chess/San.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { formatDate, OUTCOMES, RESULTS } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { inShort } from '#lib/review/explain.ts';
	import { LABELS } from '#lib/review/labels.ts';
	import Seal from '#lib/review/Seal.svelte';
	import { accuracyIn, momentMove, opponentIn, type LatestGame } from './format.ts';

	interface Props {
		latest: LatestGame;
		/** Opens its review. */
		onopen: () => void;
	}

	let { latest, onopen }: Props = $props();

	const id = $props.id();
	const { game, moment } = $derived(latest);
	const accuracy = $derived(accuracyIn(game));
	const move = $derived(moment && { from: moment.uci.slice(0, 2), to: moment.uci.slice(2, 4) });
</script>

<section
	aria-labelledby="{id}-title"
	data-slot="latest-game-card"
	data-outcome={game.outcome ?? 'none'}
	class="grid grid-cols-1 gap-3 rounded-lg bg-card p-4 text-sm text-card-foreground shadow-2"
>
	<div class="grid gap-1">
		<h2 id="{id}-title" class="text-base font-semibold">{m.today_latest_game()}</h2>
		<p dir="auto" class="wrap-anywhere">{m.today_latest_game_against({ opponent: opponentIn(game) })}</p>
		<p class="flex flex-wrap gap-x-3 tabular-nums">
			{#if game.outcome}
				<span class="font-semibold text-(--outcome-ink)">{OUTCOMES[game.outcome]}</span>
			{:else}
				<span>{RESULTS[game.result] ?? m.games_no_result()}</span>
			{/if}
			{#if game.playedOn}<span class="text-muted-foreground">{formatDate(game.playedOn)}</span>{/if}
			{#if accuracy !== null}<span>{m.today_accuracy({ percent: accuracy })}</span>{/if}
		</p>
	</div>

	{#if moment}
		<div class="flex flex-wrap items-start gap-3">
			<!-- The words beside it say the same to a screen reader. -->
			<div class="w-board-thumbnail max-w-full shrink-0" aria-hidden="true" inert>
				<Chessboard
					fen={moment.fen}
					orientation={game.mySide === 'black' ? 'b' : 'w'}
					lastMove={move}
					viewOnly
				/>
			</div>
			<div class="grid min-w-32 flex-1 gap-1">
				<h3 class="text-muted-foreground">{m.today_key_moment()}</h3>
				<p class="flex items-center gap-2 font-semibold">
					<Seal kind={moment.label} />
					<span dir="ltr"><San text={momentMove(moment)} /></span>
				</p>
				<p>{LABELS[moment.label]}</p>
				<p>{moment.explanation ? inShort(moment.explanation) : m.review_moment_missed()}</p>
			</div>
		</div>
	{:else}
		<p class="text-muted-foreground">
			{accuracy === null ? m.today_not_reviewed() : m.today_no_key_moment()}
		</p>
	{/if}

	<Button variant="outline" class="justify-self-start" onclick={onopen}>{m.today_open_review()}</Button>
</section>
