<script lang="ts">
	import Board from '#lib/board/Board.svelte';
	import {
		commands,
		type AppError,
		type MoveDto_Serialize as MoveDto,
		type PlayedDto
	} from '#lib/bindings.ts';
	import type { Color } from '#lib/chess/fen.ts';

	const btn =
		'rounded-md bg-surface px-3 py-1.5 text-sm font-medium ring-1 ring-ink/15 hover:bg-square-light focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-none disabled:opacity-40';

	const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';

	interface HistoryEntry {
		fen: string;
		played: PlayedDto | null;
	}

	let history = $state<HistoryEntry[]>([{ fen: START, played: null }]);
	let legal = $state<MoveDto[]>([]);
	let orientation = $state<Color>('w');
	let error = $state<string | null>(null);

	const current = $derived(history.at(-1)!);
	const lastPlayed = $derived(current.played);
	const lastMove = $derived(
		lastPlayed ? { from: lastPlayed.uci.slice(0, 2), to: lastPlayed.uci.slice(2, 4) } : null
	);
	const status = $derived.by(() => {
		switch (lastPlayed?.status) {
			case 'checkmate':
				return 'Checkmate.';
			case 'stalemate':
				return 'Stalemate.';
			case 'insufficientMaterial':
				return 'Draw by insufficient material.';
			default:
				return lastPlayed?.isCheck ? 'Check.' : '';
		}
	});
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

	$effect(() => {
		const fen = current.fen;
		commands
			.legalMoves(fen)
			.then((moves: MoveDto[]) => (legal = moves))
			.catch((e: unknown) => (error = messageOf(e)));
	});

	async function play(uci: string) {
		try {
			const played = await commands.playMove(current.fen, uci);
			history.push({ fen: played.fenAfter, played });
			error = null;
		} catch (e) {
			error = messageOf(e);
		}
	}

	function undo() {
		if (history.length > 1) history.pop();
	}

	function reset() {
		history = [{ fen: START, played: null }];
	}

	async function copyFen() {
		await navigator.clipboard.writeText(current.fen);
	}

	function onKeydown(event: KeyboardEvent) {
		const mod = event.ctrlKey || event.metaKey;
		if (mod && event.key === 'z') {
			event.preventDefault();
			undo();
		} else if (event.key === 'f' && !mod && !(event.target instanceof HTMLInputElement)) {
			orientation = orientation === 'w' ? 'b' : 'w';
		}
	}
</script>

<svelte:window onkeydown={onKeydown} />

<main class="mx-auto grid h-full max-w-6xl grid-cols-1 gap-6 p-6 md:grid-cols-[minmax(0,1fr)_20rem]">
	<section aria-label="Board" class="mx-auto w-full max-w-[min(80vh,100%)]">
		<Board
			fen={current.fen}
			legalMoves={legal}
			{orientation}
			{lastMove}
			check={lastPlayed?.isCheck ?? false}
			interactive={lastPlayed?.status !== 'checkmate' && lastPlayed?.status !== 'stalemate'}
			onmove={play}
		/>
	</section>

	<aside class="flex flex-col gap-4 rounded-lg bg-surface-raised p-4 shadow-sm">
		<header>
			<h1 class="text-lg font-semibold">Analysis board</h1>
			<p class="text-sm text-ink-muted">Moves are checked by the Rust core.</p>
		</header>

		<p class="min-h-6 font-medium" role="status" aria-live="polite">{status}</p>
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
			<button type="button" class={btn} onclick={() => (orientation = orientation === 'w' ? 'b' : 'w')}>
				Flip
			</button>
			<button type="button" class={btn} onclick={reset}>Reset</button>
			<button type="button" class={btn} onclick={copyFen}>Copy FEN</button>
		</div>
	</aside>
</main>
