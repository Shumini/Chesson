<script lang="ts">
	import { tick } from 'svelte';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import {
		commands,
		type AppError,
		type MoveDto_Serialize as MoveDto,
		type PlayedDto
	} from '#lib/bindings.ts';
	import { sideToMove, type Color, type Square } from '#lib/chess/fen.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';

	const btn =
		'rounded-md bg-surface px-3 py-1.5 text-sm font-medium ring-1 ring-ink/15 hover:bg-square-light focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-none disabled:opacity-40';

	const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';

	interface HistoryEntry {
		fen: string;
		played: PlayedDto | null;
	}

	let history = $state<HistoryEntry[]>([{ fen: START, played: null }]);
	// Legal moves are kept with the position they belong to, so a stale answer is never shown.
	let legal = $state.raw<{ fen: string; moves: MoveDto[] } | null>(null);
	let orientation = $state<Color>('w');
	let error = $state<string | null>(null);
	let announcement = $state('');

	const current = $derived(history.at(-1)!);
	const lastPlayed = $derived(current.played);
	const dests = $derived(legal?.fen === current.fen ? legal.moves : []);
	const lastMove = $derived(
		lastPlayed ? { from: lastPlayed.uci.slice(0, 2), to: lastPlayed.uci.slice(2, 4) } : null
	);
	const gameOver = $derived(lastPlayed?.status === 'checkmate' || lastPlayed?.status === 'stalemate');
	const status = $derived(statusText(lastPlayed));
	const movePairs = $derived.by(() => {
		const sans = history.slice(1).map((h) => h.played!.san);
		const pairs: { n: number; white: string; black?: string }[] = [];
		for (let i = 0; i < sans.length; i += 2)
			pairs.push({ n: i / 2 + 1, white: sans[i]!, black: sans[i + 1] });
		return pairs;
	});

	function messageOf(e: unknown): string {
		const appError = e as Partial<AppError>;
		return typeof appError?.message === 'string' ? appError.message : String(e);
	}

	function statusText(played: PlayedDto | null): string {
		switch (played?.status) {
			case 'checkmate':
				return 'Checkmate.';
			case 'stalemate':
				return 'Stalemate.';
			case 'insufficientMaterial':
				return 'Draw by insufficient material.';
			default:
				return played?.isCheck ? 'Check.' : '';
		}
	}

	/** Speak through the status region; clearing first makes a repeated message heard again. */
	function say(text: string) {
		announcement = '';
		void tick().then(() => (announcement = text));
	}

	$effect(() => {
		const fen = current.fen;
		commands
			.legalMoves(fen)
			.then((moves: MoveDto[]) => {
				// Replies can arrive out of order; only the current position's list is kept.
				if (fen === current.fen) legal = { fen, moves };
			})
			.catch((e: unknown) => (error = messageOf(e)));
	});

	/** Play a move given in UCI or SAN; Rust checks it. Resolves to whether it was played. */
	async function play(move: string): Promise<boolean> {
		const before = current.fen;
		try {
			const played = await commands.playMove(before, move);
			// The position changed while Rust was checking (undo, reset or another move): drop the result.
			if (current.fen !== before) return false;
			history.push({ fen: played.fenAfter, played });
			error = null;
			// Check and checkmate are already in the SAN ("+", "#"); draws are added in words.
			const draw = played.status === 'stalemate' || played.status === 'insufficientMaterial';
			const side = sideToMove(before) === 'w' ? 'White' : 'Black';
			say(`${side}: ${sanToSpeech(played.san)}.${draw ? ` ${statusText(played)}` : ''}`);
			return true;
		} catch (e) {
			error = messageOf(e);
			return false;
		}
	}

	function onBoardMove(orig: Square, dest: Square, promotion?: PromotionRole) {
		return play(toUci(orig, dest, promotion));
	}

	function undo() {
		const undone = history.length > 1 ? history.pop() : undefined;
		if (undone?.played) say(`Took back ${sanToSpeech(undone.played.san)}.`);
	}

	function reset() {
		history = [{ fen: START, played: null }];
		say('Board reset to the starting position.');
	}

	function flip() {
		orientation = orientation === 'w' ? 'b' : 'w';
		say(`Board flipped, ${orientation === 'w' ? 'white' : 'black'} at the bottom.`);
	}

	async function copyFen() {
		await navigator.clipboard.writeText(current.fen);
	}

	function isTextField(target: EventTarget | null): boolean {
		return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
	}

	function onKeydown(event: KeyboardEvent) {
		const mod = event.ctrlKey || event.metaKey;
		if (isTextField(event.target)) return;
		if (mod && event.key === 'z') {
			event.preventDefault();
			undo();
		} else if (event.key === 'f' && !mod) {
			flip();
		}
	}
</script>

<svelte:window onkeydown={onKeydown} />

<main class="mx-auto grid h-full max-w-6xl grid-cols-1 gap-6 p-6 md:grid-cols-[minmax(0,1fr)_20rem]">
	<section aria-label="Board" class="mx-auto w-full max-w-[min(80vh,100%)]">
		<Chessboard
			fen={current.fen}
			{orientation}
			{dests}
			{lastMove}
			check={lastPlayed?.isCheck ?? false}
			viewOnly={gameOver}
			onmove={onBoardMove}
		/>
	</section>

	<aside class="flex flex-col gap-4 rounded-lg bg-surface-raised p-4 shadow-sm">
		<header>
			<h1 class="text-lg font-semibold">Analysis board</h1>
			<p class="text-sm text-ink-muted">Moves are checked by the Rust core.</p>
		</header>

		<MoveInput onsubmit={play} disabled={gameOver} />

		<!-- One live region: the spoken move (screen readers only) and the visible game status. -->
		<p class="min-h-6 font-medium" role="status" aria-live="polite">
			<span class="sr-only">{announcement}</span>
			<span aria-hidden="true">{status}</span>
		</p>
		{#if error}
			<p class="text-sm text-red-600" role="alert">{error}</p>
		{/if}

		<ol
			class="grid max-h-80 grid-cols-[2.5rem_1fr_1fr] gap-x-2 gap-y-1 overflow-y-auto font-mono text-sm"
			aria-label="Moves"
		>
			{#each movePairs as pair (pair.n)}
				<li class="contents">
					<span class="text-ink-muted">{pair.n}.</span>
					<span>{pair.white}</span>
					<span>{pair.black ?? ''}</span>
				</li>
			{/each}
		</ol>

		<div class="mt-auto flex flex-wrap gap-2">
			<button type="button" class={btn} onclick={undo} disabled={history.length < 2}>Undo</button>
			<button type="button" class={btn} onclick={flip}>Flip</button>
			<button type="button" class={btn} onclick={reset}>Reset</button>
			<button type="button" class={btn} onclick={copyFen}>Copy FEN</button>
		</div>
	</aside>
</main>
