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
	import type { PuzzleOnBoard } from './puzzle-board.svelte.ts';

	interface Props {
		board: PuzzleOnBoard;
		/** Plays a move, in UCI. What goes wrong is thrown. */
		play: (uci: string) => Promise<void>;
		onerror: (message: string) => void;
	}

	let { board, play, onerror }: Props = $props();

	const { fen, last, side, hint, isMyTurn } = $derived(board);

	// Legal moves are kept with their position, so that a late answer is never shown.
	let legal = $state.raw<{ fen: string; moves: Move[] } | null>(null);
	$effect(() => {
		if (!isMyTurn) return;
		const asked = fen;
		commands
			.legalMoves(asked)
			.then((moves) => {
				if (asked === board.fen) legal = { fen: asked, moves };
			})
			.catch((e: unknown) => onerror(messageOf(e)));
	});
	const dests = $derived(isMyTurn && legal && legal.fen === fen ? legal.moves : []);

	const square = $derived(last?.uci.slice(2, 4) ?? '');
	const shapes: DrawShape[] = $derived(
		hint && isSquare(hint) ? [{ orig: hint as Square, brush: 'green' }] : []
	);

	async function move(orig: Square, dest: Square, promotion?: PromotionRole) {
		try {
			await play(toUci(orig, dest, promotion));
		} catch (e) {
			onerror(messageOf(e));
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
		viewOnly={!isMyTurn}
		onmove={move}
	/>
	{#if isSquare(square) && (board.wrong || board.isJustSolved)}
		<!-- The seals with the cross and the tick. Their words are in the panel. -->
		<BoardMark kind={board.wrong ? 'miss' : 'good'} {square} orientation={side} />
	{/if}
</div>
