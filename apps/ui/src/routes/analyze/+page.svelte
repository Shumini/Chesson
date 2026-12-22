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
	import Chessboard from '#lib/board/Chessboard.svelte';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import { pageShortcut } from '#lib/board/keyboard.ts';
	import { commands, type AppError, type MoveDto_Serialize as MoveDto } from '#lib/bindings.ts';
	import { sideToMove, type Square } from '#lib/chess/fen.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Kbd, KbdGroup } from '#lib/components/ui/kbd/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';

	// Undo is Cmd+Z on Apple keyboards and Ctrl+Z elsewhere; the handler accepts both.
	const undoModifier = /Mac|iPhone|iPad/.test(navigator.userAgent) ? '⌘' : 'Ctrl';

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

	/** The line shown above the moves: the result, or whose turn it is. */
	function positionStatus({ fen, played }: HistoryEntry): string {
		const toMove = sideToMove(fen) === 'w' ? 'White' : 'Black';
		switch (played?.status) {
			case 'checkmate':
				return `Checkmate. ${toMove === 'White' ? 'Black' : 'White'} wins.`;
			case 'stalemate':
			case 'insufficientMaterial':
				return statusText(played);
			default:
				return `${played?.isCheck ? 'Check. ' : ''}${toMove} to move.`;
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
			const side = sideToMove(before) === 'w' ? 'White' : 'Black';
			say(`${side}: ${sanToSpeech(played.san)}.${draw ? ` ${statusText(played)}` : ''}`);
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
		if (undone?.played) say(`Took back ${sanToSpeech(undone.played.san)}.`);
	}

	function reset() {
		history = [{ fen: START, played: null }];
		typedError = null;
		say('Board reset to the starting position.');
	}

	function flip() {
		orientation = orientation === 'w' ? 'b' : 'w';
		say(`Board flipped, ${orientation === 'w' ? 'white' : 'black'} at the bottom.`);
	}

	async function copyFen() {
		try {
			await navigator.clipboard.writeText(current.fen);
			toast.success('Position copied as FEN.');
		} catch {
			toast.error('Could not copy the position. Allow clipboard access and try again.');
		}
	}

	function isTextField(target: EventTarget | null): boolean {
		return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
	}

	function onKeydown(event: KeyboardEvent) {
		const action = pageShortcut(event, {
			inTextField: isTextField(event.target),
			// The board's root carries data-slot="chessboard"; its square grid takes the focus.
			onBoard: event.target instanceof Element && event.target.closest('[data-slot="chessboard"]') !== null
		});
		if (action === 'undo') {
			event.preventDefault();
			undo();
		} else if (action === 'flip') {
			flip();
		}
	}
</script>

<svelte:head>
	<title>Analyze · Chesson</title>
</svelte:head>

<svelte:window onkeydown={onKeydown} />

<!-- The board is the largest square that fits beside (or above) the panel: lib/layout/BoardScreen.svelte. -->
<BoardScreen panelLabel="Game">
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
				<h1 class="text-xl font-semibold">Analysis board</h1>
				<Card.Description>
					Drag, click or type moves. On the board, press <Kbd>F</Kbd> to flip it. Press
					<KbdGroup><Kbd>{undoModifier}</Kbd><Kbd>Z</Kbd></KbdGroup> to take a move back.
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

				<h2 class="text-sm font-medium">Moves</h2>
				<ScrollArea
					class="min-h-moves flex-1 contain-size"
					viewportLabel="Moves"
					bind:viewportRef={moveListViewport}
				>
					{#if movePairs.length === 0}
						<p class="text-sm text-muted-foreground">No moves yet.</p>
					{:else}
						<ol class="grid max-w-xs grid-cols-move-pairs gap-x-4 gap-y-1 pr-3 text-sm tabular-nums">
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
					size="sm"
					onclick={undo}
					disabled={history.length < 2}
					aria-keyshortcuts="Control+Z Meta+Z"
				>
					<Undo2Icon data-icon="inline-start" />Undo
				</Button>
				<Button variant="outline" size="sm" onclick={flip}>
					<FlipVerticalIcon data-icon="inline-start" />Flip
				</Button>
				<Button variant="outline" size="sm" onclick={reset}>
					<RotateCcwIcon data-icon="inline-start" />Reset
				</Button>
				<Button variant="outline" size="sm" onclick={copyFen}>
					<CopyIcon data-icon="inline-start" />Copy FEN
				</Button>
			</Card.Footer>
		</Card.Root>
	{/snippet}
</BoardScreen>
