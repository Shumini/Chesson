/**
 * Adapters between the legal moves the Rust core reports and what chessground expects.
 * Nothing here decides legality: it only reshapes Rust's answer.
 */
import type { Config } from '@lichess-org/chessground/config';
import type { Dests, Key } from '@lichess-org/chessground/types';
import type { MoveDto_Serialize as MoveDto } from '#lib/bindings.ts';
import { isSquare, type Color, type Square } from '#lib/chess/fen.ts';
import type { MoveMethod } from './look.svelte.ts';

/** The part of a Rust `MoveDto` the board needs. */
export type LegalMove = Pick<MoveDto, 'from' | 'to' | 'promotion'>;

/**
 * Promotion pieces in UCI letters, in the order the chooser shows them: the queen, then the knight, which is the
 * usual reason not to take a queen.
 */
export const PROMOTION_ROLES = ['q', 'n', 'r', 'b'] as const;
export type PromotionRole = (typeof PROMOTION_ROLES)[number];

export type CgColor = 'white' | 'black';

export function toCgColor(color: Color): CgColor {
	return color === 'w' ? 'white' : 'black';
}

/**
 * What a mouse or a finger can do on the board for the player's way to move pieces (FR-APP-09). A move from the
 * keyboard is forced past this.
 */
export function inputOf(method: MoveMethod): Pick<Config, 'draggable' | 'selectable'> {
	return { draggable: { enabled: method !== 'click' }, selectable: { enabled: method !== 'drag' } };
}

/** Group Rust's legal moves into chessground's `movable.dests` map (origin square to target squares). */
export function toDests(moves: readonly LegalMove[]): Dests {
	const dests: Dests = new Map();
	for (const { from, to } of moves) {
		if (!isSquare(from) || !isSquare(to)) continue;
		const targets = dests.get(from);
		if (!targets) dests.set(from, [to]);
		else if (!targets.includes(to)) targets.push(to);
	}
	return dests;
}

/** Target squares Rust allows for the piece on `from`, without duplicates from promotion choices. */
export function targetsFrom(moves: readonly LegalMove[], from: Square): Square[] {
	return (toDests(moves.filter((m) => m.from === from)).get(from) ?? []) as Square[];
}

/**
 * Promotion pieces Rust allows for this origin and target, in the chooser's order.
 * Empty when the move is not a promotion, so the board can play it straight away.
 */
export function promotionChoices(moves: readonly LegalMove[], orig: string, dest: string): PromotionRole[] {
	const offered = new Set(
		moves.filter((m) => m.from === orig && m.to === dest && m.promotion).map((m) => m.promotion)
	);
	return PROMOTION_ROLES.filter((role) => offered.has(role));
}

/** UCI text for a move, e.g. "e7e8q". Rust's `playMove` accepts it as well as SAN. */
export function toUci(orig: Square, dest: Square, promotion?: PromotionRole): string {
	return `${orig}${dest}${promotion ?? ''}`;
}

/** Chessground's last-move highlight from a `{ from, to }` pair; invalid squares are dropped. */
export function toLastMove(move: { from: string; to: string } | null | undefined): Key[] | undefined {
	const keys = move ? [move.from, move.to].filter(isSquare) : [];
	return keys.length > 0 ? keys : undefined;
}
