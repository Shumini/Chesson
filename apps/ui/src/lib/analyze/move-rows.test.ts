import { describe, expect, it } from 'vitest';
import {
	alternative,
	isInSideLine,
	lastOf,
	movesById,
	numbered,
	pathTo,
	spoken,
	toRows
} from './move-rows.ts';
import { SIDE_LINES, study } from '../../stories/studies.ts';

const moves = movesById(SIDE_LINES);

/** The rows as text, to compare at a glance. */
function written(rows: ReturnType<typeof toRows>, of = moves): string[] {
	const san = (id: number | null | 'before') => (typeof id === 'number' ? of.get(id)!.san : (id ?? ''));
	return rows.map((row) => {
		if (row.kind === 'pair') return `${row.number} | ${san(row.white)} | ${san(row.black)}`;
		const lines = row.lines.map(({ tokens }) =>
			tokens
				.map((token) =>
					token.kind === 'move'
						? token.label
						: token.kind === 'comment'
							? `{${token.text}}`
							: token.kind === 'open'
								? '('
								: ')'
				)
				.join(' ')
		);
		return ['  ', row.comment, ...lines].join(' / ');
	});
}

// Verifies: FR-ANA-03
describe('toRows', () => {
	it('puts side lines and comments below their move, and goes on with the main line', () => {
		expect(written(toRows(SIDE_LINES))).toEqual([
			'1 | e4 | e5',
			'   /  / 1... c5 2. Nf3 {The open Sicilian} 2... d6 ( 2... Nc6 3. d4 ) / 1... e6',
			'2 | Nf3 | ',
			'   / Attacks the pawn',
			'2 | before | Nc6'
		]);
	});

	it('starts with Black where the position does', () => {
		const black = study('4k3/4p3/8/8/8/8/4P3/4K3 b - - 0 7', [
			['e5', 0, '4k3/8/8/4p3/8/8/4P3/4K3 w - - 0 8'],
			['e4', 1, '4k3/8/8/4p3/4P3/8/8/4K3 b - - 0 8']
		]);
		expect(written(toRows(black), movesById(black))).toEqual(['7 | before | e5', '8 | e4 | ']);
	});
});

describe('moves in the tree', () => {
	const byName = (san: string) => SIDE_LINES.moves.find((move) => move.san === san)!;

	it('have a number and a spoken form', () => {
		expect(numbered(moves, byName('Nc6'))).toBe('2... Nc6');
		expect(numbered(moves, byName('Nf3'))).toBe('2. Nf3');
		// Verifies: FR-ACC-03
		expect(spoken(moves, byName('Nf3'))).toBe('White: knight to f3.');
		expect(spoken(moves, SIDE_LINES.moves[0]!)).toBe('Start position.');
	});

	it('lead to the start, the end and the lines beside them', () => {
		const e5 = byName('e5').id;
		const c5 = byName('c5').id;
		expect(pathTo(moves, c5)).toEqual([0, byName('e4').id, c5]);
		expect(moves.get(lastOf(moves, c5))!.san).toBe('d6');
		expect(alternative(moves, e5, 1)).toBe(c5);
		expect(alternative(moves, c5, -1)).toBe(e5);
		expect(alternative(moves, e5, -1)).toBeNull();
		expect(alternative(moves, 0, 1)).toBeNull();
		expect(isInSideLine(moves, lastOf(moves, c5))).toBe(true);
		expect(isInSideLine(moves, e5)).toBe(false);
	});
});
