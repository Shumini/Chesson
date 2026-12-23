<!--
	@component
	The position that the player is at, on a board where they can play on from there.
-->
<script lang="ts">
	import type { DrawShape } from '@lichess-org/chessground/draw';
	import { untrack } from 'svelte';
	import { commands, type MoveDto_Serialize as Move } from '#lib/bindings.ts';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import type { Square } from '#lib/chess/fen.ts';
	import { messageOf } from '#lib/errors.ts';
	import { sounds } from '#lib/sounds/sounds.svelte.ts';
	import type { Analyze } from './analyze.svelte.ts';

	interface Props {
		analyze: Analyze;
		shapes: DrawShape[];
		/** Why a move could not be played, or the legal ones not be read. */
		error: string | null;
	}

	let { analyze, shapes, error = $bindable() }: Props = $props();

	const current = $derived(analyze.current);
	// Legal moves are kept with their position, so that a late answer is never shown.
	let legal = $state.raw<{ fen: string; moves: Move[] } | null>(null);
	const dests = $derived(legal?.fen === current.fen ? legal.moves : []);
	const lastMove = $derived(
		current.uci ? { from: current.uci.slice(0, 2), to: current.uci.slice(2, 4) } : null
	);

	$effect(() => {
		const { fen } = current;
		commands
			.legalMoves(fen)
			.then((moves) => {
				if (fen === current.fen) legal = { fen, moves };
			})
			.catch((e: unknown) => (error = messageOf(e)));
	});

	/** Where the player was before, or `null` while the moves are not there yet. */
	let before = untrack(() => (analyze.isLoaded ? current.id : null));
	$effect(() => {
		const { id, parent, san, isCheck } = current;
		// A move that was played, or one step forward. Jumps and steps back are silent.
		if (parent !== null && parent === before) untrack(() => sounds.playMove({ san, isCheck }));
		before = analyze.isLoaded ? id : null;
	});

	async function play(orig: Square, dest: Square, promotion?: PromotionRole) {
		try {
			await analyze.play(toUci(orig, dest, promotion));
			error = null;
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<Chessboard
	fen={current.fen}
	orientation={analyze.orientation}
	{dests}
	{lastMove}
	{shapes}
	check={current.isCheck}
	viewOnly={current.status !== 'ongoing' || !analyze.isLoaded}
	onmove={play}
/>
