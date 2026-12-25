<!--
	@component
	The board of a puzzle, from the player's side. It shows whether the last move was right, by a tick or a cross on its
	square, and the piece to move after a hint.
-->
<script lang="ts">
	import type { DrawShape } from '@lichess-org/chessground/draw';
	import { commands, type MoveDto_Serialize as Move } from '#lib/bindings.ts';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import { isSquare, type Square } from '#lib/chess/fen.ts';
	import { messageOf } from '#lib/errors.ts';
	import BoardMark from '#lib/review/BoardMark.svelte';
	import type { Training } from './training.svelte.ts';

	interface Props {
		training: Training;
	}

	let { training }: Props = $props();

	const { fen, last, side, hint } = $derived(training);

	// Legal moves are kept with their position, so that a late answer is never shown.
	let legal = $state.raw<{ fen: string; moves: Move[] } | null>(null);
	$effect(() => {
		if (!training.isMyTurn) return;
		const asked = fen;
		commands
			.legalMoves(asked)
			.then((moves) => {
				if (asked === training.fen) legal = { fen: asked, moves };
			})
			.catch((e: unknown) => (training.error = messageOf(e)));
	});
	const dests = $derived(training.isMyTurn && legal && legal.fen === fen ? legal.moves : []);

	const square = $derived(last?.uci.slice(2, 4) ?? '');
	const isLastOfAll = $derived(training.isOver && training.at === training.puzzle?.moves.length);
	const shapes: DrawShape[] = $derived(
		hint && isSquare(hint) ? [{ orig: hint as Square, brush: 'green' }] : []
	);

	async function play(orig: Square, dest: Square, promotion?: PromotionRole) {
		try {
			await training.play(toUci(orig, dest, promotion));
		} catch (e) {
			training.error = messageOf(e);
		}
	}
</script>

<div class="relative">
	<Chessboard
		{fen}
		orientation={side}
		{dests}
		lastMove={last ? { from: last.uci.slice(0, 2), to: last.uci.slice(2, 4) } : null}
		{shapes}
		check={last?.isCheck}
		viewOnly={!training.isMyTurn}
		onmove={play}
	/>
	{#if isSquare(square) && (training.wrong || (isLastOfAll && training.puzzle?.stage.kind === 'solved'))}
		<!-- The seals with the cross and the tick. Their words are in the panel. -->
		<BoardMark kind={training.wrong ? 'miss' : 'good'} {square} orientation={side} />
	{/if}
</div>
