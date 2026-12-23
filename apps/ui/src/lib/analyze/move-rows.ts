/** Puts the tree of moves in the rows in which the move list shows it. */

import type { StudyDto_Serialize as Study, StudyMoveDto_Serialize as StudyMove } from '#lib/bindings.ts';
import { sideToMove, type Color } from '#lib/chess/fen.ts';
import { sanToSpeech } from '#lib/chess/speech.ts';
import { m } from '#lib/paraglide/messages.js';

export type { Study, StudyMove };

/** The moves by their id. */
export type MoveMap = ReadonlyMap<number, StudyMove>;

export const movesById = (study: Study): MoveMap => new Map(study.moves.map((move) => [move.id, move]));

/** The number that the move has in the game, and who plays it. */
export function placeOf(moves: MoveMap, move: StudyMove): { number: string; color: Color } | null {
	const before = move.parent === null ? undefined : moves.get(move.parent);
	if (!before) return null;
	return { number: before.fen.split(' ')[5] ?? '1', color: sideToMove(before.fen) };
}

/** `2. Nf3` or `2... Nc6`. Empty for the start position. */
export function numbered(moves: MoveMap, move: StudyMove): string {
	const place = placeOf(moves, move);
	return place ? `${place.number}.${place.color === 'w' ? '' : '..'} ${move.san}` : '';
}

/** `White: Knight to f3, check.` */
export function spoken(moves: MoveMap, move: StudyMove): string {
	const place = placeOf(moves, move);
	if (!place) return m.analysis_at_start();
	const words = { move: sanToSpeech(move.san) };
	const played = place.color === 'w' ? m.analysis_white_played(words) : m.analysis_black_played(words);
	// Check and checkmate are in the move already.
	if (move.status === 'stalemate')
		return m.analysis_played_and_drawn({ played, result: m.analysis_stalemate() });
	if (move.status === 'insufficientMaterial')
		return m.analysis_played_and_drawn({ played, result: m.analysis_insufficient_material() });
	return played;
}

/** A piece of a side line. */
export type Token =
	| { kind: 'move'; id: number; label: string }
	| { kind: 'comment'; text: string }
	| { kind: 'open' | 'close' };

export type Row =
	/** Two moves of the main line. `white` is `'before'` if White's move stands further up. */
	| { kind: 'pair'; number: string; white: number | 'before'; black: number | null }
	/** What is said about the move before it, and what else could have been played there. */
	| { kind: 'aside'; after: number; comment: string; lines: { id: number; tokens: Token[] }[] };

function sideLine(moves: MoveMap, first: number): Token[] {
	const tokens: Token[] = [];
	let isNumbered = true;
	/** Writes a move, and what is said about it. */
	const write = (move: StudyMove) => {
		const isWhite = placeOf(moves, move)?.color === 'w';
		const label = isNumbered || isWhite ? numbered(moves, move) : move.san;
		tokens.push({ kind: 'move', id: move.id, label });
		if (move.comment) tokens.push({ kind: 'comment', text: move.comment });
		isNumbered = move.comment !== '';
	};
	let move = moves.get(first);
	if (move) write(move);
	while (move) {
		const [main, ...others]: number[] = move.children;
		const next: StudyMove | undefined = main === undefined ? undefined : moves.get(main);
		if (next) write(next);
		for (const other of others) {
			tokens.push({ kind: 'open' }, ...sideLine(moves, other), { kind: 'close' });
			isNumbered = true;
		}
		move = next;
	}
	return tokens;
}

export function toRows(study: Study): Row[] {
	const moves = movesById(study);
	const rows: Row[] = [];
	let move: StudyMove | undefined = study.moves[0];
	if (move?.comment) rows.push({ kind: 'aside', after: move.id, comment: move.comment, lines: [] });
	while (move) {
		const [main, ...others]: number[] = move.children;
		const next: StudyMove | undefined = main === undefined ? undefined : moves.get(main);
		if (next) {
			const { number, color } = placeOf(moves, next)!;
			const last = rows.at(-1);
			if (color === 'w') rows.push({ kind: 'pair', number, white: next.id, black: null });
			else if (last?.kind === 'pair') last.black = next.id;
			else rows.push({ kind: 'pair', number, white: 'before', black: next.id });
			if (next.comment || others.length > 0) {
				const lines = others.map((id) => ({ id, tokens: sideLine(moves, id) }));
				rows.push({ kind: 'aside', after: next.id, comment: next.comment, lines });
			}
		}
		move = next;
	}
	return rows;
}

/** The moves from the start to this one. */
export function pathTo(moves: MoveMap, id: number): number[] {
	const path: number[] = [];
	for (let move = moves.get(id); move; move = move.parent === null ? undefined : moves.get(move.parent))
		path.unshift(move.id);
	return path;
}

/** The end of the line that goes on from this move. */
export function lastOf(moves: MoveMap, id: number): number {
	let last = id;
	for (let next = moves.get(id)?.children[0]; next !== undefined; next = moves.get(next)?.children[0])
		last = next;
	return last;
}

/** The move that was played instead of this one, one line further down (`1`) or up (`-1`). */
export function alternative(moves: MoveMap, id: number, step: 1 | -1): number | null {
	const parent = moves.get(id)?.parent;
	const siblings = parent === null || parent === undefined ? [] : (moves.get(parent)?.children ?? []);
	return siblings[siblings.indexOf(id) + step] ?? null;
}

/** Whether a side line leads to this move, which can then be moved up. */
export function isInSideLine(moves: MoveMap, id: number): boolean {
	const path = pathTo(moves, id);
	return path.some((step, i) => i > 0 && moves.get(path[i - 1]!)!.children[0] !== step);
}

/** Signs for moves, by PGN's numeric codes. The other codes are about positions. */
export const GLYPHS: Readonly<Record<number, { sign: string; name: string }>> = {
	1: { sign: '!', name: m.glyph_good() },
	2: { sign: '?', name: m.glyph_mistake() },
	3: { sign: '!!', name: m.glyph_brilliant() },
	4: { sign: '??', name: m.glyph_blunder() },
	5: { sign: '!?', name: m.glyph_interesting() },
	6: { sign: '?!', name: m.glyph_dubious() }
};
