<!--
  Chessboard. Chessground (the Lichess board) draws the position and handles mouse, touch and drag.
  A transparent ARIA grid on top keeps the board playable by keyboard and screen reader.
  The board never decides legality: `dests` are the legal moves from Rust's `legalMoves`.
  Its look comes from the player's settings: board theme, piece set and palette (FR-UI-01, FR-UI-05), coordinates, how
  fast pieces glide, and whether they are dragged or clicked (FR-APP-09).
-->
<script lang="ts">
	import '@lichess-org/chessground/assets/chessground.base.css';
	import '#lib/board/chessboard.css';
	import '#lib/board/pieces-cburnett.css';
	import '#lib/board/pieces-chesson-regular.css';
	import { Chessground } from '@lichess-org/chessground';
	import type { Api } from '@lichess-org/chessground/api';
	import type { Config } from '@lichess-org/chessground/config';
	import { sameColor, sameEndpoints, type DrawShape } from '@lichess-org/chessground/draw';
	import type { Key } from '@lichess-org/chessground/types';
	import { tick, untrack } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { prefersReducedMotion } from 'svelte/motion';
	import BoardArrows, { type Drawing } from '#lib/board/BoardArrows.svelte';
	import BoardGrid from '#lib/board/BoardGrid.svelte';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import PromotionPicker from '#lib/board/PromotionPicker.svelte';
	import {
		brushOf,
		motionDuration,
		trackSquareTones,
		type BoardTheme,
		type PiecePalette,
		type PieceSet
	} from '#lib/board/theme.ts';
	import {
		inputOf,
		promotionChoices,
		targetsFrom,
		toCgColor,
		toDests,
		toLastMove,
		type LegalMove,
		type PromotionRole
	} from '#lib/board/moves.ts';
	import {
		describeSquare,
		isSquare,
		pieceName,
		piecesFromFen,
		sideToMove,
		type Color,
		type Square
	} from '#lib/chess/fen.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	interface Props {
		/** Position to show, as FEN. */
		fen: string;
		/** Side shown at the bottom. */
		orientation?: Color;
		/** Legal moves Rust's `legalMoves` returned for this `fen`; empty while unknown. */
		dests?: readonly LegalMove[];
		/** Squares of the move that led to this position, highlighted on the board. */
		lastMove?: { from: string; to: string } | null;
		/** Whether the side to move is in check. */
		check?: boolean;
		/** Side to move; read from the FEN when not given. */
		turnColor?: Color;
		/** Allow no moves, by pointer or keyboard. The board can still be explored and arrows drawn. */
		viewOnly?: boolean;
		/** Arrows and circles drawn by the app, such as engine lines. Users can draw their own with right-click. */
		shapes?: DrawShape[];
		/**
		 * Called for each move the user makes, after any promotion choice. The piece stays where it was
		 * dropped until the returned value (or promise) settles; then the board shows `fen` again, so a
		 * move the app rejects snaps back.
		 */
		onmove?: (orig: Square, dest: Square, promotion?: PromotionRole) => unknown;
		/** Board theme, instead of the player's. The high-contrast appearance always shows the High contrast board. */
		board?: BoardTheme;
		/** Piece set, instead of the player's. */
		pieceSet?: PieceSet;
		/** Colours of the Chesson Regular pieces, instead of the player's. cburnett has one look. */
		palette?: PiecePalette;
	}

	let {
		fen,
		orientation = 'w',
		dests = [],
		lastMove = null,
		check = false,
		turnColor,
		viewOnly = false,
		shapes = [],
		onmove,
		board: ownBoard,
		pieceSet: ownPieceSet,
		palette: ownPalette
	}: Props = $props();

	const look = $derived(boardLook.current);
	const board = $derived(ownBoard ?? look.theme);
	const pieceSet = $derived(ownPieceSet ?? look.pieceSet);
	const palette = $derived(ownPalette ?? look.palette);

	const uid = $props.id();

	let wrapper = $state<HTMLElement>();
	let grid = $state<ReturnType<typeof BoardGrid>>();
	let api: Api | undefined;

	let feedback = $state('');

	interface PendingPromotion {
		orig: Square;
		dest: Square;
		choices: PromotionRole[];
		color: Color;
	}

	/** Always null. As the value of a writable `$derived`, it resets that state whenever `position` changes. */
	function noneFor(_position: string): null {
		return null;
	}

	// Half-made moves belong to the position they started in. These are writable deriveds: every new
	// `fen` resets them, also when the game later comes back to the position they were made in.
	let selected = $derived<Square | null>(noneFor(fen));
	let promotion = $derived<PendingPromotion | null>(noneFor(fen));

	const turn = $derived(turnColor ?? sideToMove(fen));
	const pieces = $derived(piecesFromFen(fen));
	const targets = $derived(new Set(selected ? targetsFrom(dests, selected) : []));

	// What the player has drawn, and what they are drawing now.
	let drawn = $state.raw<DrawShape[]>([]);
	let drawing = $state.raw<DrawShape | null>(null);

	/** Chessground keeps changing its own list, so this is a copy. */
	function showDrawn() {
		drawn = [...(api?.state.drawable.shapes ?? [])];
	}

	/** Shows the arrow under the mouse until the button is let go. */
	function followDrawing() {
		requestAnimationFrame(() => {
			const current = api?.state.drawable.current;
			const next = current?.mouseSq ? { orig: current.orig, dest: current.dest, brush: current.brush } : null;
			if (next?.orig !== drawing?.orig || next?.dest !== drawing?.dest || next?.brush !== drawing?.brush) {
				drawing = next;
			}
			if (current) followDrawing();
		});
	}

	function drawingOf({ orig, dest, brush = 'green' }: DrawShape): Drawing[] {
		if (!isSquare(orig) || (dest && !isSquare(dest))) return [];
		return [{ orig, dest, ...brushOf(brush) }];
	}

	const drawings = $derived.by(() => {
		// Drawing the same arrow again takes it away, which it announces by fading.
		const again =
			drawing && drawn.find((shape) => sameEndpoints(shape, drawing!) && sameColor(shape, drawing!));
		const own = drawing && !again ? [...drawn, drawing] : drawn;
		return [
			...shapes.flatMap(drawingOf),
			...own.flatMap((shape) =>
				drawingOf(shape).map((look) =>
					shape === again ? { ...look, opacity: `calc(${look.opacity} / 2)` } : look
				)
			)
		];
	});

	function positionConfig(): Config {
		return { fen, turnColor: toCgColor(turn), check, lastMove: toLastMove(lastMove) };
	}

	function movableConfig(): Config {
		return { movable: { color: viewOnly ? undefined : toCgColor(turn), dests: toDests(dests) } };
	}

	/** Pieces glide for the --duration-piece motion token (FR-UI-07), which the board's `data-speed` picks. */
	const animationOf = (element: HTMLElement) => ({
		enabled: !prefersReducedMotion.current,
		duration: motionDuration(element, '--duration-piece')
	});

	// Chessground is created once on its element and only reconfigured afterwards.
	const chessground: Attachment<HTMLElement> = (element) => {
		const ground = untrack(() =>
			Chessground(element, {
				...positionConfig(),
				orientation: toCgColor(orientation),
				coordinates: true,
				// Ranks along the a-file (or the h-file when flipped), so the labels sit in the left corners.
				ranksPosition: 'left',
				disableContextMenu: true,
				blockTouchScroll: true,
				animation: animationOf(element),
				...inputOf(look.moveMethod),
				highlight: { lastMove: true, check: true },
				movable: {
					free: false,
					color: viewOnly ? undefined : toCgColor(turn),
					dests: toDests(dests),
					showDests: true,
					events: { after: onBoardMove }
				},
				premovable: { enabled: false },
				// Chessground follows the mouse while the player draws, and BoardArrows shows the result.
				drawable: { enabled: true, visible: false, onChange: showDrawn },
				events: { select: syncSelection }
			})
		);
		api = ground;
		const stopTones = trackSquareTones(element);
		// Before chessground, which keeps the event to itself.
		element.addEventListener('mousedown', followDrawing, { capture: true });
		return () => {
			stopTones();
			element.removeEventListener('mousedown', followDrawing, { capture: true });
			ground.destroy();
			api = undefined;
		};
	};

	// The effects below push props into chessground's imperative API; moving them to one attachment
	// is tracked in https://github.com/Shumini/Chesson/issues/12.
	// A new position also drops chessground's own selection.
	let shownFen: string | undefined;
	$effect(() => {
		const config = positionConfig();
		if (config.fen !== shownFen) api?.selectSquare(null);
		shownFen = config.fen;
		setPosition(config);
	});

	$effect(() => {
		const config = movableConfig();
		api?.set(config);
	});

	$effect(() => {
		const color = toCgColor(orientation);
		untrack(() => {
			if (!api || api.state.orientation === color) return;
			api.set({ orientation: color });
			// Flipping drops chessground's selection and moves squares under the grid cells:
			// keep the picked-up piece and the keyboard focus on the same squares.
			if (selected) api.selectSquare(selected);
			grid?.keepFocus();
		});
	});

	// Runs after the board has the attribute of the new speed.
	$effect(() => {
		void look.speed;
		if (api) api.set({ animation: animationOf(api.state.dom.elements.board) });
	});

	$effect(() => {
		api?.set(inputOf(look.moveMethod));
	});

	/** A new position also takes away what the player has drawn. */
	function setPosition(config: Config) {
		api?.set(config);
		showDrawn();
	}

	/** Show `fen` and Rust's legal moves again, undoing anything chessground did on its own. */
	function resync() {
		setPosition({ ...positionConfig(), ...movableConfig() });
	}

	function syncSelection() {
		const key = api?.state.selected;
		selected = key && isSquare(key) ? key : null;
	}

	/**
	 * A press on the board gives it the focus, so that its shortcuts work (FR-APP-05). Chessground prevents what the
	 * browser would do. The squares don't take it, because the arrow keys would then go from square to square.
	 */
	function takeFocus() {
		if (!wrapper?.contains(document.activeElement)) wrapper?.focus({ preventScroll: true });
	}

	function announce(message: string) {
		feedback = '';
		void tick().then(() => (feedback = message));
	}

	// True while the app checks a move; the board waits for its answer before taking another.
	let checking = false;

	function commit(orig: Square, dest: Square, role?: PromotionRole) {
		checking = true;
		void Promise.resolve(onmove?.(orig, dest, role)).finally(() => {
			checking = false;
			resync();
		});
	}

	// Chessground has moved the piece on its own board; ask for a promotion piece if Rust needs one.
	function onBoardMove(orig: Key, dest: Key) {
		selected = null;
		if (!isSquare(orig) || !isSquare(dest)) return;
		const choices = promotionChoices(dests, orig, dest);
		if (choices.length > 0) promotion = { orig, dest, choices, color: turn };
		else commit(orig, dest);
	}

	function choosePromotion(role: PromotionRole) {
		if (!promotion) return;
		const { orig, dest } = promotion;
		promotion = null;
		commit(orig, dest, role);
	}

	// Escape, or a press outside the chooser, puts the pawn back.
	function cancelPromotion() {
		if (!promotion) return;
		promotion = null;
		resync();
		announce(m.board_promotion_cancelled());
	}

	function clearSelection() {
		api?.selectSquare(null);
		syncSelection();
		announce(m.board_selection_cleared());
	}

	function capitalized(text: string): string {
		return text.charAt(0).toLocaleUpperCase(getLocale()) + text.slice(1);
	}

	/** Enter or Space on a square: pick up a piece, or move the picked-up piece there. */
	function activate(square: Square) {
		if (!api || checking || promotion) return;
		if (viewOnly) return announce(m.board_moves_disabled());
		const current = api.state.selected && isSquare(api.state.selected) ? api.state.selected : null;
		if (current === square) return clearSelection();
		if (current && targetsFrom(dests, current).includes(square)) {
			// Chessground plays the move and reports it through onBoardMove, exactly like a click. Forced, so that
			// the keyboard also works for a player who only drags.
			api.selectSquare(square, true);
			syncSelection();
			return;
		}
		const piece = pieces.get(square);
		const moves = targetsFrom(dests, square);
		if (piece && moves.length > 0) {
			api.selectSquare(square);
			syncSelection();
			return announce(
				m.board_piece_selected({
					piece: capitalized(pieceName(piece)),
					square,
					squares: joined(moves)
				})
			);
		}
		if (current) return announce(m.board_not_legal({ square }));
		if (dests.length === 0) return announce(m.board_no_legal_moves());
		if (piece?.color === turn) {
			return announce(m.board_piece_stuck({ piece: capitalized(pieceName(piece)), square }));
		}
		announce(turn === 'w' ? m.board_no_white_piece({ square }) : m.board_no_black_piece({ square }));
	}

	/** Escape puts the piece back. */
	function onKey(event: KeyboardEvent): boolean {
		if (event.key !== 'Escape' || !selected) return false;
		clearSelection();
		return true;
	}

	function cellLabel(square: Square): string {
		const marks = [
			describeSquare(square, pieces.get(square)),
			selected === square ? m.board_selected() : '',
			targets.has(square) ? m.board_legal_move() : ''
		];
		return joined(marks.filter(Boolean));
	}
</script>

<!--
	The squares go right to the edge: no frame, only 6 px corners and a hairline that keeps the light squares apart from
	a light page. data-board picks the board theme's tokens; data-slot, data-pieces and data-palette are the hooks for
	chessboard.css and the piece CSS.
-->
<div data-board={board} class="w-full rounded-sm shadow-2 ring-1 ring-border">
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		bind:this={wrapper}
		tabindex="-1"
		onpointerdown={takeFocus}
		data-slot="chessboard"
		data-pieces={pieceSet}
		data-palette={palette}
		data-speed={look.speed}
		data-coordinates={look.coordinates}
		data-view-only={viewOnly || undefined}
		class="relative isolate aspect-square w-full outline-none select-none"
	>
		<!--
		Chessground's own DOM is visual only; the grid below is what assistive technology reads.
		In every language White has a1 on the left (NFR-I18N-04), so neither follows the direction of the text.
		Chessground adds the `cg-wrap` class to this element itself.
	-->
		<div aria-hidden="true" dir="ltr" {@attach chessground}></div>
		<BoardArrows {drawings} {orientation} />

		<BoardGrid
			bind:this={grid}
			{orientation}
			label={turn === 'w' ? m.board_label_white() : m.board_label_black()}
			describedby="{uid}-help"
			describe={cellLabel}
			onactivate={activate}
			onkey={onKey}
		/>

		<p id="{uid}-help" class="sr-only">
			{m.board_help()}
		</p>
		<p class="sr-only" role="status" aria-live="polite">{feedback}</p>

		{#if promotion}
			<PromotionPicker
				square={promotion.dest}
				choices={promotion.choices}
				color={promotion.color}
				{orientation}
				{pieceSet}
				{palette}
				onchoose={choosePromotion}
				oncancel={cancelPromotion}
			/>
		{/if}
	</div>
</div>
