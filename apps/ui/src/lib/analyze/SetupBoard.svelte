<!--
	@component
	The board of the position editor (FR-ANA-02). Pieces are dragged or clicked to any square, and off the board to remove
	them. With another tool, a click puts the chosen piece on a square or empties it, and so does drawing over several.
-->
<script lang="ts">
	import '@lichess-org/chessground/assets/chessground.base.css';
	import '#lib/board/chessboard.css';
	import '#lib/board/pieces-cburnett.css';
	import '#lib/board/pieces-chesson-regular.css';
	import { Chessground } from '@lichess-org/chessground';
	import type { Api } from '@lichess-org/chessground/api';
	import { tick, untrack } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import BoardGrid from '#lib/board/BoardGrid.svelte';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { toCgColor } from '#lib/board/moves.ts';
	import { trackSquareTones } from '#lib/board/theme.ts';
	import { describeSquare, isSquare, pieceName, type Color, type Square } from '#lib/chess/fen.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Setup } from './setup.svelte.ts';

	interface Props {
		setup: Setup;
		orientation: Color;
	}

	let { setup, orientation }: Props = $props();

	const uid = $props.id();
	let api: Api | undefined;
	let grid = $state<ReturnType<typeof BoardGrid>>();
	/** The piece that the keyboard has picked up. */
	let carried = $state<Square | null>(null);
	let feedback = $state('');

	const look = $derived(boardLook.current);
	const moves = $derived(setup.tool === 'move');

	const chessground: Attachment<HTMLElement> = (element) => {
		let isMoved = false;
		const ground = untrack(() =>
			Chessground(element, {
				fen: setup.draft.board,
				orientation: toCgColor(orientation),
				ranksPosition: 'left',
				disableContextMenu: true,
				animation: { enabled: false },
				highlight: { lastMove: false, check: false },
				// A king takes no rook along here, and a pawn no other pawn.
				autoCastle: false,
				movable: { free: true, color: 'both', showDests: false },
				premovable: { enabled: false },
				draggable: { deleteOnDropOff: true },
				drawable: { enabled: false },
				events: {
					move: (from, to) => {
						isMoved = true;
						if (isSquare(from) && isSquare(to)) setup.move(from, to);
						carried = null;
					},
					// Follows each move too, and otherwise means that a piece was dropped beside the board.
					change: () => {
						if (!isMoved) void setup.change({ board: ground.getFen() });
						isMoved = false;
					}
				}
			})
		);
		api = ground;
		const stopTones = trackSquareTones(element);
		return () => {
			stopTones();
			ground.destroy();
			api = undefined;
		};
	};

	$effect(() => {
		const { board } = setup.draft;
		// Chessground already shows what it changed itself.
		if (api && api.getFen() !== board) api.set({ fen: board, lastMove: undefined });
	});

	$effect(() => {
		const color = toCgColor(orientation);
		untrack(() => {
			if (!api || api.state.orientation === color) return;
			api.set({ orientation: color });
			grid?.keepFocus();
		});
	});

	$effect(() => {
		if (moves) return;
		carried = null;
		api?.selectSquare(null);
	});

	function announce(message: string) {
		feedback = '';
		void tick().then(() => (feedback = message));
	}

	const describe = (square: Square) => describeSquare(square, setup.pieces.get(square));

	/** Uses the chosen piece on a square. */
	function use(square: Square) {
		if (setup.tool === 'move') return;
		setup.put(square, setup.tool === 'remove' ? null : setup.tool);
	}

	function activate(square: Square) {
		if (setup.tool !== 'move') {
			use(square);
			return announce(describe(square));
		}
		const piece = setup.pieces.get(square);
		if (carried) {
			setup.move(carried, square);
			carried = null;
			api?.selectSquare(null);
			announce(describe(square));
		} else if (piece) {
			carried = square;
			// Lets go of a piece that was clicked. It would be moved here.
			api?.selectSquare(null);
			api?.selectSquare(square);
			announce(m.setup_carrying({ piece: pieceName(piece), square }));
		}
	}

	function onkey(event: KeyboardEvent, square: Square): boolean {
		if (event.key === 'Delete' || event.key === 'Backspace') {
			setup.put(square, null);
			announce(describe(square));
		} else if (event.key === 'Escape' && carried) {
			carried = null;
			api?.selectSquare(null);
			announce(m.board_selection_cleared());
		} else return false;
		return true;
	}

	/** The square under the pointer. */
	function squareAt(event: PointerEvent & { currentTarget: HTMLElement }): Square | null {
		const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
		const column = Math.floor(((event.clientX - left) / width) * 8);
		const row = Math.floor(((event.clientY - top) / height) * 8);
		const isWhite = orientation === 'w';
		const square = 'abcdefgh'.charAt(isWhite ? column : 7 - column) + String(isWhite ? 8 - row : row + 1);
		return isSquare(square) ? square : null;
	}

	/** The square that the pointer was on last while it draws. */
	let drawnAt: Square | null = null;

	function draw(event: PointerEvent & { currentTarget: HTMLElement }) {
		const square = squareAt(event);
		if (!square || square === drawnAt) return;
		drawnAt = square;
		use(square);
	}
</script>

<div data-board={look.theme} class="w-full rounded-sm shadow-2 ring-1 ring-border">
	<div
		data-slot="chessboard"
		data-pieces={look.pieceSet}
		data-palette={look.palette}
		data-coordinates={look.coordinates}
		data-view-only={!moves || undefined}
		class="relative isolate aspect-square w-full select-none"
	>
		<div aria-hidden="true" dir="ltr" {@attach chessground}></div>
		<BoardGrid
			bind:this={grid}
			{orientation}
			label={m.setup_board()}
			describedby="{uid}-help"
			describe={(square) =>
				square === carried ? joined([describe(square), m.board_selected()]) : describe(square)}
			onactivate={activate}
			{onkey}
		/>
		{#if !moves}
			<!-- Over chessground, which would drag the pieces. The keyboard uses the grid. -->
			<div
				aria-hidden="true"
				data-slot="setup-canvas"
				class="absolute inset-0 z-20 touch-none"
				onpointerdown={(event) => {
					if (event.button !== 0) return;
					event.currentTarget.setPointerCapture(event.pointerId);
					drawnAt = null;
					draw(event);
				}}
				onpointermove={(event) => {
					if (event.currentTarget.hasPointerCapture(event.pointerId)) draw(event);
				}}
			></div>
		{/if}
		<p id="{uid}-help" class="sr-only">{m.setup_board_help()}</p>
		<p class="sr-only" role="status" aria-live="polite">{feedback}</p>
	</div>
</div>
