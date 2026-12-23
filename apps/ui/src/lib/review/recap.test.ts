import { expect, it } from 'vitest';
import { highlightOf } from './recap.ts';
import type { Label } from './labels.ts';

const player = (moves: Partial<Record<Label, number>>) => ({
	accuracy: 80,
	rating: 1600,
	counts: (Object.entries(moves) as [Label, number][]).map(([label, moves]) => ({ label, moves }))
});

// Verifies: FR-REV-22
it('praises the best kind of move that the player made', () => {
	const white = player({ brilliant: 0, great: 2, best: 20, blunder: 1 });
	const black = player({ brilliant: 1, great: 0, best: 3 });
	const report = { white, black };
	expect(highlightOf(report, 'white')).toEqual({ kind: 'great', moves: 2, side: 'white' });
	expect(highlightOf(report, 'black')).toEqual({ kind: 'brilliant', moves: 1, side: 'black' });
	// In other people's games, of either player.
	expect(highlightOf(report, null)).toEqual({ kind: 'brilliant', moves: 1, side: 'black' });
	const even = { white: player({ best: 4 }), black: player({ best: 9 }) };
	expect(highlightOf(even, null)).toEqual({ kind: 'best', moves: 9, side: 'black' });
});

// Verifies: FR-REV-22
it('praises nothing where there is nothing to praise', () => {
	const report = { white: player({ good: 0, book: 3, blunder: 4 }), black: player({}) };
	expect(highlightOf(report, 'white')).toBeNull();
	expect(highlightOf(report, 'black')).toBeNull();
	expect(highlightOf(report, null)).toBeNull();
});
