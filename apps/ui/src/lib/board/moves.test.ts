import { describe, expect, it } from 'vitest';
import {
	promotionChoices,
	targetsFrom,
	toCgColor,
	toDests,
	toLastMove,
	toUci,
	type LegalMove
} from '#lib/board/moves.ts';

const move = (uci: string): LegalMove => ({
	from: uci.slice(0, 2),
	to: uci.slice(2, 4),
	promotion: uci[4] ?? null
});

// Some of white's legal moves in "4k3/1P6/8/8/8/8/8/4K2R w K - 0 1", shaped like Rust's `legalMoves` result.
const PROMOTION_POSITION = [
	'b7b8n',
	'b7b8b',
	'b7b8r',
	'b7b8q',
	'e1d1',
	'e1d2',
	'e1e2',
	'e1f2',
	'e1f1',
	'e1g1',
	'h1h2'
].map(move);

describe('toDests', () => {
	it('groups legal moves by origin square', () => {
		const dests = toDests(['e2e3', 'e2e4', 'g1f3', 'g1h3'].map(move));
		expect(dests).toEqual(
			new Map([
				['e2', ['e3', 'e4']],
				['g1', ['f3', 'h3']]
			])
		);
	});

	it('lists a promotion target once although Rust reports one move per piece', () => {
		expect(toDests(PROMOTION_POSITION).get('b7')).toEqual(['b8']);
	});

	it('keeps castling as the king move to its target square, as Rust encodes it', () => {
		expect(toDests(PROMOTION_POSITION).get('e1')).toContain('g1');
	});

	it('returns an empty map when there are no legal moves', () => {
		expect(toDests([]).size).toBe(0);
	});

	it('ignores malformed squares instead of passing them to chessground', () => {
		expect(toDests([{ from: 'z9', to: 'e4', promotion: null }]).size).toBe(0);
	});
});

describe('targetsFrom', () => {
	it('lists target squares for one piece without duplicates', () => {
		expect(targetsFrom(PROMOTION_POSITION, 'b7')).toEqual(['b8']);
		expect(targetsFrom(PROMOTION_POSITION, 'h1')).toEqual(['h2']);
		expect(targetsFrom(PROMOTION_POSITION, 'a1')).toEqual([]);
	});
});

describe('promotionChoices', () => {
	// Verifies: FR-APP-16
	it('offers the promotion pieces Rust allows, the queen first', () => {
		expect(promotionChoices(PROMOTION_POSITION, 'b7', 'b8')).toEqual(['q', 'n', 'r', 'b']);
	});

	it('is empty for ordinary moves, so they are played without a chooser', () => {
		expect(promotionChoices(PROMOTION_POSITION, 'h1', 'h2')).toEqual([]);
		expect(promotionChoices(PROMOTION_POSITION, 'e1', 'g1')).toEqual([]);
	});

	it('only offers what Rust reports', () => {
		expect(promotionChoices(['a7a8q', 'a7a8n'].map(move), 'a7', 'a8')).toEqual(['q', 'n']);
	});
});

describe('small conversions', () => {
	it('builds UCI text', () => {
		expect(toUci('e2', 'e4')).toBe('e2e4');
		expect(toUci('b7', 'b8', 'q')).toBe('b7b8q');
	});

	it('maps colours to chessground names', () => {
		expect(toCgColor('w')).toBe('white');
		expect(toCgColor('b')).toBe('black');
	});

	it('converts the last move for highlighting', () => {
		expect(toLastMove({ from: 'e2', to: 'e4' })).toEqual(['e2', 'e4']);
		expect(toLastMove(null)).toBeUndefined();
		expect(toLastMove({ from: '', to: '' })).toBeUndefined();
	});
});
