<!--
  Chessboard. Chessground (the Lichess board) draws the position and handles mouse, touch and drag.
  A transparent ARIA grid on top keeps the board playable by keyboard and screen reader.
  The board never decides legality: `dests` are the legal moves from Rust's `legalMoves`.
  Its look comes from the board theme, piece set and palette (FR-UI-01, FR-UI-05).
-->
<script lang="ts">
	import '@lichess-org/chessground/assets/chessground.base.css';
	import '#lib/board/chessboard.css';
	import '#lib/board/pieces-cburnett.css';
	import '#lib/board/pieces-chesson-regular.css';
	import { Chessground } from '@lichess-org/chessground';
	import type { Api } from '@lichess-org/chessground/api';
	import type { Config } from '@lichess-org/chessground/config';
	import type { DrawShape } from '@lichess-org/chessground/draw';
	import type { Key } from '@lichess-org/chessground/types';
	import { tick, untrack } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { prefersReducedMotion } from 'svelte/motion';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { navigateSquare, toRows } from '#lib/board/keyboard.ts';
	import {
		DEFAULT_BOARD_THEME,
		DEFAULT_PALETTE,
		DEFAULT_PIECE_SET,
		pieceDuration,
		pieceImage,
		trackSquareTones,
		type BoardTheme,
		type PiecePalette,
		type PieceSet
	} from '#lib/board/theme.ts';
	import {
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
		orderedSquares,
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
		/** Board theme. The high-contrast appearance always shows the High contrast board. */
		board?: BoardTheme;
		/** Piece set: Chesson's own, or cburnett. */
		pieceSet?: PieceSet;
		/** Colours of the Chesson Regular pieces; cburnett has one look. */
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
		board = DEFAULT_BOARD_THEME,
		pieceSet = DEFAULT_PIECE_SET,
		palette = DEFAULT_PALETTE
	}: Props = $props();

	const uid = $props.id();
	const ROLE_LABELS: Record<PromotionRole, string> = {
		q: m.board_queen(),
		r: m.board_rook(),
		b: m.board_bishop(),
		n: m.board_knight()
	};

	let gridEl = $state<HTMLDivElement>();
	let api: Api | undefined;

	let cursor = $state<Square>('e2');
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
	const rows = $derived(toRows(orderedSquares(orientation)));
	const targets = $derived(new Set(selected ? targetsFrom(dests, selected) : []));

	function positionConfig(): Config {
		return { fen, turnColor: toCgColor(turn), check, lastMove: toLastMove(lastMove) };
	}

	function movableConfig(): Config {
		return { movable: { color: viewOnly ? undefined : toCgColor(turn), dests: toDests(dests) } };
	}

	// Chessground is created once on its element and only reconfigured afterwards.
	const chessground: Attachment<HTMLElement> = (element) => {
		// Pieces glide for the --duration-piece motion token (FR-UI-07).
		const duration = pieceDuration(element);
		const ground = untrack(() =>
			Chessground(element, {
				...positionConfig(),
				orientation: toCgColor(orientation),
				coordinates: true,
				// Ranks along the a-file (or the h-file when flipped), so the labels sit in the left corners.
				ranksPosition: 'left',
				disableContextMenu: true,
				blockTouchScroll: true,
				animation: { enabled: !prefersReducedMotion.current, duration },
				highlight: { lastMove: true, check: true },
				movable: {
					free: false,
					color: viewOnly ? undefined : toCgColor(turn),
					dests: toDests(dests),
					showDests: true,
					events: { after: onBoardMove }
				},
				premovable: { enabled: false },
				drawable: { enabled: true, visible: true, autoShapes: $state.snapshot(shapes) as DrawShape[] },
				events: { select: syncSelection }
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

	// The effects below push props into chessground's imperative API; moving them to one attachment
	// is tracked in https://github.com/Shumini/Chesson/issues/12.
	// A new position also drops chessground's own selection.
	let shownFen: string | undefined;
	$effect(() => {
		const config = positionConfig();
		if (config.fen !== shownFen) api?.selectSquare(null);
		shownFen = config.fen;
		api?.set(config);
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
			if (gridEl?.contains(document.activeElement)) focusCell(cursor);
		});
	});

	$effect(() => {
		api?.set({ animation: { enabled: !prefersReducedMotion.current } });
	});

	$effect(() => {
		api?.setAutoShapes($state.snapshot(shapes) as DrawShape[]);
	});

	function modalWhile(open: boolean): Attachment<HTMLDialogElement> {
		return (dialog) => {
			if (open && !dialog.open) dialog.showModal();
			else if (!open && dialog.open) dialog.close();
		};
	}

	/** Show `fen` and Rust's legal moves again, undoing anything chessground did on its own. */
	function resync() {
		api?.set({ ...positionConfig(), ...movableConfig() });
	}

	function syncSelection() {
		const key = api?.state.selected;
		selected = key && isSquare(key) ? key : null;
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

	// Escape, or the dialog closing any other way, puts the pawn back.
	function cancelPromotion() {
		if (!promotion) return;
		promotion = null;
		resync();
		announce(m.board_promotion_cancelled());
	}

	function focusCell(square: Square) {
		gridEl?.querySelector<HTMLElement>(`[data-square="${square}"]`)?.focus();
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
			// Chessground plays the move and reports it through onBoardMove, exactly like a click.
			api.selectSquare(square);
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

	function onCellKeydown(event: KeyboardEvent, square: Square) {
		if (event.altKey) return;
		const next = navigateSquare(square, event, orientation);
		if (next) {
			event.preventDefault();
			cursor = next;
			focusCell(next);
		} else if (event.key === 'Enter' || event.key === ' ') {
			event.preventDefault();
			activate(square);
		} else if (event.key === 'Escape' && selected) {
			event.preventDefault();
			clearSelection();
		}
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
	The frame: a 4 px edge in the board's deep tone with 10 px corners, on elevation 3. data-board picks the
	board theme's tokens for the frame and everything in it; data-slot, data-pieces and data-palette are the
	hooks for chessboard.css and the piece CSS.
-->
<div data-board={board} class="w-full rounded-md bg-board-edge p-1 shadow-3">
	<div
		data-slot="chessboard"
		data-pieces={pieceSet}
		data-palette={palette}
		data-view-only={viewOnly || undefined}
		class="relative isolate aspect-square w-full select-none"
	>
		<!--
		Chessground's own DOM is visual only; the grid below is what assistive technology reads.
		In every language White has a1 on the left (NFR-I18N-04), so neither follows the direction of the text.
		Chessground adds the `cg-wrap` class to this element itself.
	-->
		<div aria-hidden="true" dir="ltr" {@attach chessground}></div>

		<div
			bind:this={gridEl}
			role="grid"
			dir="ltr"
			aria-label={turn === 'w' ? m.board_label_white() : m.board_label_black()}
			aria-describedby="{uid}-help"
			class="pointer-events-none absolute inset-0 z-10 flex flex-col"
		>
			<!-- Cells are positional: flipping the board moves squares through them, so they are keyed by index. -->
			{#each rows as row, r (r)}
				<div role="row" class="flex flex-1">
					{#each row as square, c (c)}
						<div
							role="gridcell"
							tabindex={square === cursor ? 0 : -1}
							data-square={square}
							class="flex-1"
							onfocus={() => (cursor = square)}
							onkeydown={(event) => onCellKeydown(event, square)}
							onclick={() => activate(square)}
						>
							<span class="sr-only">{cellLabel(square)}</span>
						</div>
					{/each}
				</div>
			{/each}
		</div>

		<p id="{uid}-help" class="sr-only">
			{m.board_help()}
		</p>
		<p class="sr-only" role="status" aria-live="polite">{feedback}</p>

		<dialog
			{@attach modalWhile(promotion !== null)}
			aria-labelledby="{uid}-promotion"
			class="m-auto rounded-lg bg-popover p-4 text-popover-foreground shadow-4 ring-1 ring-foreground/10 backdrop:bg-overlay"
			onclose={cancelPromotion}
		>
			{#if promotion}
				<h2 id="{uid}-promotion" class="mb-3 text-sm font-semibold">{m.board_promote()}</h2>
				<div class="flex flex-wrap gap-2">
					{#each promotion.choices as role (role)}
						<Button
							variant="outline"
							size="icon-lg"
							class="size-16 p-1"
							aria-label={ROLE_LABELS[role]}
							onclick={() => choosePromotion(role)}
						>
							<img src={pieceImage(pieceSet, palette, promotion.color, role)} alt="" class="size-full" />
						</Button>
					{/each}
				</div>
			{/if}
		</dialog>
	</div>
</div>
