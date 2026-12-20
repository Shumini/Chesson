<!--
  Interactive chessboard. It draws a position and reports move attempts;
  it never decides legality itself (the Rust core does, through `legalMoves`).
  Supports click-to-move, drag-and-drop, and full keyboard play:
  arrow keys move a cursor, Enter or Space picks up and drops a piece.
-->
<script lang="ts">
	import {
		describeSquare,
		isLightSquare,
		orderedSquares,
		piecesFromFen,
		sideToMove,
		stepSquare,
		type Color,
		type Square
	} from '#lib/chess/fen.ts';

	export interface BoardMove {
		uci: string;
		from: string;
		to: string;
		promotion: string | null;
	}

	interface Props {
		fen: string;
		legalMoves: BoardMove[];
		orientation?: Color;
		lastMove?: { from: string; to: string } | null;
		check?: boolean;
		interactive?: boolean;
		pieceSet?: string;
		onmove?: (uci: string) => void;
	}

	let {
		fen,
		legalMoves,
		orientation = 'w',
		lastMove = null,
		check = false,
		interactive = true,
		pieceSet = 'cburnett',
		onmove
	}: Props = $props();

	const pieces = $derived(piecesFromFen(fen));
	const squares = $derived(orderedSquares(orientation));
	const turn = $derived(sideToMove(fen));
	const checkedKing = $derived(
		check ? [...pieces].find(([, p]) => p.role === 'K' && p.color === turn)?.[0] : undefined
	);

	let selected = $state<Square | null>(null);
	let cursor = $state<Square>('e2');
	let promotion = $state<{ from: string; to: string; options: BoardMove[] } | null>(null);
	let drag = $state<{ from: Square; x: number; y: number } | null>(null);
	let boardEl: HTMLDivElement | undefined = $state();

	const targets = $derived(
		selected ? new Set(legalMoves.filter((m) => m.from === selected).map((m) => m.to)) : new Set<string>()
	);

	// Drop stale selections when the position changes.
	$effect(() => {
		void fen;
		selected = null;
		promotion = null;
	});

	function pieceUrl(square: Square): string | null {
		const p = pieces.get(square);
		return p ? `/pieces/${pieceSet}/${p.color}${p.role}.svg` : null;
	}

	function canPick(square: Square): boolean {
		return interactive && legalMoves.some((m) => m.from === square);
	}

	function tryMove(from: Square, to: Square): boolean {
		const candidates = legalMoves.filter((m) => m.from === from && m.to === to);
		if (candidates.length === 0) return false;
		if (candidates.length > 1 || candidates[0]?.promotion) {
			promotion = { from, to, options: candidates };
			return true;
		}
		onmove?.(candidates[0]!.uci);
		selected = null;
		return true;
	}

	function activate(square: Square) {
		if (!interactive) return;
		if (selected && selected !== square && tryMove(selected, square)) return;
		selected = selected === square || !canPick(square) ? null : square;
	}

	function onKeydown(event: KeyboardEvent) {
		const steps: Record<string, [number, number]> = {
			ArrowLeft: [-1, 0],
			ArrowRight: [1, 0],
			ArrowUp: [0, -1],
			ArrowDown: [0, 1]
		};
		const step = steps[event.key];
		if (step) {
			event.preventDefault();
			cursor = stepSquare(cursor, step[0], step[1], orientation);
			boardEl?.querySelector<HTMLElement>(`[data-square="${cursor}"]`)?.focus();
		} else if (event.key === 'Escape') {
			selected = null;
			promotion = null;
		}
	}

	function onPointerDown(event: PointerEvent, square: Square) {
		if (!canPick(square) || event.button !== 0) return;
		selected = square;
		drag = { from: square, x: event.clientX, y: event.clientY };
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
	}

	function onPointerMove(event: PointerEvent) {
		if (drag) drag = { ...drag, x: event.clientX, y: event.clientY };
	}

	function onPointerUp(event: PointerEvent) {
		if (!drag) return;
		const from = drag.from;
		drag = null;
		const el = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('[data-square]');
		const to = el?.dataset.square as Square | undefined;
		if (to && to !== from) tryMove(from, to);
	}

	function choosePromotion(move: BoardMove) {
		promotion = null;
		selected = null;
		onmove?.(move.uci);
	}
</script>

<div
	bind:this={boardEl}
	class="relative grid aspect-square w-full touch-none grid-cols-8 select-none overflow-hidden rounded-md shadow-sm"
	role="grid"
	aria-label="Chessboard, {turn === 'w' ? 'white' : 'black'} to move"
	tabindex="-1"
	onkeydown={onKeydown}
	onpointermove={onPointerMove}
	onpointerup={onPointerUp}
>
	{#each squares as square (square)}
		{@const url = pieceUrl(square)}
		{@const isTarget = targets.has(square)}
		<button
			type="button"
			data-square={square}
			class="relative aspect-square outline-none focus-visible:z-10 focus-visible:ring-4 focus-visible:ring-accent focus-visible:ring-inset"
			class:bg-square-light={isLightSquare(square)}
			class:bg-square-dark={!isLightSquare(square)}
			tabindex={square === cursor ? 0 : -1}
			aria-label={describeSquare(square, pieces.get(square))}
			aria-pressed={selected === square}
			onclick={() => activate(square)}
			onfocus={() => (cursor = square)}
			onpointerdown={(e) => onPointerDown(e, square)}
		>
			{#if lastMove && (lastMove.from === square || lastMove.to === square)}
				<span class="absolute inset-0 bg-square-highlight"></span>
			{/if}
			{#if selected === square}
				<span class="absolute inset-0 bg-square-highlight"></span>
			{/if}
			{#if checkedKing === square}
				<span class="absolute inset-0 rounded-full bg-square-check blur-sm"></span>
			{/if}
			{#if url}
				<img
					src={url}
					alt=""
					draggable="false"
					class="pointer-events-none absolute inset-0 h-full w-full"
					class:opacity-30={drag?.from === square}
				/>
			{/if}
			{#if isTarget}
				<span
					class="pointer-events-none absolute inset-0 m-auto rounded-full {url
						? 'h-full w-full border-[6px] border-move-dot'
						: 'h-1/3 w-1/3 bg-move-dot'}"
				></span>
			{/if}
			{#if orientation === 'w' ? square[0] === 'a' : square[0] === 'h'}
				<span
					class="pointer-events-none absolute top-0.5 left-1 text-[10px] font-semibold opacity-60"
					aria-hidden="true"
				>
					{square[1]}
				</span>
			{/if}
			{#if orientation === 'w' ? square[1] === '1' : square[1] === '8'}
				<span
					class="pointer-events-none absolute right-1 bottom-0 text-[10px] font-semibold opacity-60"
					aria-hidden="true"
				>
					{square[0]}
				</span>
			{/if}
		</button>
	{/each}

	{#if promotion}
		<div
			class="absolute inset-0 z-20 grid place-items-center bg-black/40"
			role="dialog"
			aria-label="Choose promotion piece"
		>
			<div class="flex gap-2 rounded-lg bg-surface-raised p-3 shadow-lg">
				{#each promotion.options as option (option.uci)}
					{@const role = (option.promotion ?? 'q').toUpperCase()}
					<button
						type="button"
						class="h-16 w-16 rounded-md hover:bg-square-highlight focus-visible:ring-4 focus-visible:ring-accent"
						aria-label="Promote to {{ Q: 'queen', R: 'rook', B: 'bishop', N: 'knight' }[role] ?? role}"
						onclick={() => choosePromotion(option)}
					>
						<img src="/pieces/{pieceSet}/{turn}{role}.svg" alt="" class="h-full w-full" />
					</button>
				{/each}
			</div>
		</div>
	{/if}
</div>

{#if drag && pieceUrl(drag.from)}
	<img
		src={pieceUrl(drag.from)}
		alt=""
		class="pointer-events-none fixed z-50 h-20 w-20 -translate-x-1/2 -translate-y-1/2"
		style="left: {drag.x}px; top: {drag.y}px"
	/>
{/if}
