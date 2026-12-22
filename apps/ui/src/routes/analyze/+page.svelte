<script module lang="ts">
	import type { PlayedDto } from '#lib/bindings.ts';
	import type { Color } from '#lib/chess/fen.ts';

	const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';

	interface HistoryEntry {
		fen: string;
		played: PlayedDto | null;
	}

	// Belongs to the app, not to one visit of the page, so the board is as it was after a look at another screen.
	let history = $state<HistoryEntry[]>([{ fen: START, played: null }]);
	let orientation = $state<Color>('w');
</script>

<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import { tick } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { catalogue } from '#lib/actions/catalogue.ts';
	import Keys from '#lib/actions/Keys.svelte';
	import { ariaShortcut, keyLabels } from '#lib/actions/keys.ts';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import { commands, type MoveDto_Serialize as MoveDto } from '#lib/bindings.ts';
	import { sideToMove, type Square } from '#lib/chess/fen.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import { m } from '#lib/paraglide/messages.js';

	// Legal moves are kept with the position they belong to, so a stale answer is never shown.
	let legal = $state.raw<{ fen: string; moves: MoveDto[] } | null>(null);
	// A move made on the board, or the legal moves, could not be loaded.
	let error = $state<string | null>(null);
	// The last typed move was not played; shown on the move field.
	let typedError = $state<string | null>(null);
	let announcement = $state('');
	let moveListViewport = $state<HTMLElement | null>(null);

	const current = $derived(history.at(-1)!);
	const lastPlayed = $derived(current.played);
	const dests = $derived(legal?.fen === current.fen ? legal.moves : []);
	const lastMove = $derived(
		lastPlayed ? { from: lastPlayed.uci.slice(0, 2), to: lastPlayed.uci.slice(2, 4) } : null
	);
	const gameOver = $derived(lastPlayed?.status === 'checkmate' || lastPlayed?.status === 'stalemate');
	const status = $derived(positionStatus(current));
	const movePairs = $derived.by(() => {
		const sans = history.slice(1).map((h) => h.played!.san);
		const pairs: { n: number; white: string; black?: string }[] = [];
		for (let i = 0; i < sans.length; i += 2)
			pairs.push({ n: i / 2 + 1, white: sans[i]!, black: sans[i + 1] });
		return pairs;
	});

	function statusText(played: PlayedDto | null): string {
		switch (played?.status) {
			case 'checkmate':
				return m.analysis_checkmate();
			case 'stalemate':
				return m.analysis_stalemate();
			case 'insufficientMaterial':
				return m.analysis_insufficient_material();
			default:
				return played?.isCheck ? m.analysis_check() : '';
		}
	}

	/** The line shown above the moves: the result, or whose turn it is. */
	function positionStatus({ fen, played }: HistoryEntry): string {
		const isWhite = sideToMove(fen) === 'w';
		switch (played?.status) {
			case 'checkmate':
				return isWhite ? m.analysis_checkmate_black_wins() : m.analysis_checkmate_white_wins();
			case 'stalemate':
			case 'insufficientMaterial':
				return statusText(played);
			default:
				if (played?.isCheck)
					return isWhite ? m.analysis_check_white_to_move() : m.analysis_check_black_to_move();
				return isWhite ? m.analysis_white_to_move() : m.analysis_black_to_move();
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

	// Keep the newest move in view as the list grows.
	$effect(() => {
		if (movePairs.length > 0 && moveListViewport) moveListViewport.scrollTop = moveListViewport.scrollHeight;
	});

	/**
	 * Play a move given in UCI or SAN; Rust checks it. Resolves to whether it was played; when Rust
	 * rejects it, `onError` gets the reason.
	 */
	async function play(move: string, onError: (message: string) => void): Promise<boolean> {
		const before = current.fen;
		try {
			const played = await commands.playMove(before, move);
			// The position changed while Rust was checking (undo, reset or another move): drop the result.
			// Asks `history` itself, because `current` stands still once the player has left the page.
			if (history.at(-1)!.fen !== before) return false;
			history.push({ fen: played.fenAfter, played });
			error = null;
			typedError = null;
			// Check and checkmate are already in the SAN ("+", "#"); draws are added in words.
			const draw = played.status === 'stalemate' || played.status === 'insufficientMaterial';
			const spoken = { move: sanToSpeech(played.san) };
			const text =
				sideToMove(before) === 'w' ? m.analysis_white_played(spoken) : m.analysis_black_played(spoken);
			say(draw ? m.analysis_played_and_drawn({ played: text, result: statusText(played) }) : text);
			return true;
		} catch (e) {
			onError(messageOf(e));
			return false;
		}
	}

	function onBoardMove(orig: Square, dest: Square, promotion?: PromotionRole) {
		return play(toUci(orig, dest, promotion), (message) => (error = message));
	}

	function onTypedMove(move: string): Promise<boolean> {
		typedError = null;
		return play(move, (message) => (typedError = message));
	}

	function undo() {
		const undone = history.length > 1 ? history.pop() : undefined;
		typedError = null;
		if (undone?.played) say(m.analysis_took_back({ move: sanToSpeech(undone.played.san) }));
	}

	function reset() {
		history = [{ fen: START, played: null }];
		typedError = null;
		say(m.analysis_board_reset());
	}

	function flip() {
		orientation = orientation === 'w' ? 'b' : 'w';
		say(orientation === 'w' ? m.analysis_flipped_white() : m.analysis_flipped_black());
	}

	async function copyFen() {
		try {
			await navigator.clipboard.writeText(current.fen);
			toast.success(m.analysis_fen_copied());
		} catch {
			toast.error(m.analysis_fen_not_copied());
		}
	}

	offerActions({
		'undo-move': { run: undo, disabled: () => history.length < 2 },
		'flip-board': { run: flip },
		'reset-board': { run: reset },
		'copy-fen': { run: () => void copyFen() }
	});
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_analyze() })}</title>
</svelte:head>

<!-- The board is the largest square that fits beside (or above) the panel: lib/layout/BoardScreen.svelte. -->
<BoardScreen panelLabel={m.analysis_game()}>
	{#snippet board()}
		<Chessboard
			fen={current.fen}
			{orientation}
			{dests}
			{lastMove}
			check={lastPlayed?.isCheck ?? false}
			viewOnly={gameOver}
			onmove={onBoardMove}
		/>
	{/snippet}

	{#snippet panel()}
		<Card.Root size="sm" class="min-h-min flex-1">
			<Card.Header>
				<h1 class="text-xl font-semibold">{m.analysis_title()}</h1>
				<Card.Description>
					{#each m.analysis_help.parts() as part, i (i)}
						{#if part.type === 'text'}{part.value}{:else if part.type === 'markup-standalone'}<Keys
								keys={keyLabels(
									catalogue[part.name === 'commands' ? 'show-commands' : 'show-shortcuts'].shortcut!
								)}
							/>{/if}
					{/each}
				</Card.Description>
			</Card.Header>

			<Card.Content class="min-h-min flex-1">
				<!-- One live region: the spoken move (screen readers only) and the visible game status. -->
				<p class="font-medium" role="status" aria-live="polite">
					<span class="sr-only">{announcement}</span>
					<span aria-hidden="true">{status}</span>
				</p>
				{#if error}
					<p class="text-sm text-destructive" role="alert">{error}</p>
				{/if}

				<h2 class="text-sm font-medium">{m.analysis_moves()}</h2>
				<ScrollArea
					class="min-h-moves flex-1 contain-size"
					viewportLabel={m.analysis_moves()}
					bind:viewportRef={moveListViewport}
				>
					{#if movePairs.length === 0}
						<p class="text-sm text-muted-foreground">{m.analysis_no_moves()}</p>
					{:else}
						<!-- Moves are written from left to right in every language. -->
						<ol
							dir="ltr"
							class="grid max-w-xs grid-cols-move-pairs gap-x-4 gap-y-1 pe-3 text-sm tabular-nums"
						>
							{#each movePairs as pair (pair.n)}
								<li class="contents">
									<span class="text-muted-foreground tabular-nums">{pair.n}.</span>
									<span>{pair.white}</span>
									<span>{pair.black ?? ''}</span>
								</li>
							{/each}
						</ol>
					{/if}
				</ScrollArea>
			</Card.Content>

			<Separator />

			<Card.Content>
				<MoveInput onsubmit={onTypedMove} error={typedError} disabled={gameOver} />
			</Card.Content>

			<Separator />

			<Card.Footer class="flex-wrap gap-2">
				<Button
					variant="outline"
					onclick={undo}
					disabled={history.length < 2}
					aria-keyshortcuts={ariaShortcut('Mod+Z')}
				>
					<Undo2Icon data-icon="inline-start" class="rtl:-scale-x-100" />{m.common_undo()}
				</Button>
				<Button variant="outline" onclick={flip}>
					<FlipVerticalIcon data-icon="inline-start" />{m.analysis_flip()}
				</Button>
				<Button variant="outline" onclick={reset}>
					<RotateCcwIcon data-icon="inline-start" />{m.analysis_reset()}
				</Button>
				<Button variant="outline" onclick={copyFen}>
					<CopyIcon data-icon="inline-start" />{m.analysis_copy_fen()}
				</Button>
			</Card.Footer>
		</Card.Root>
	{/snippet}
</BoardScreen>
