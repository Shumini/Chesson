/** What the recap in front of a review praises (FR-REV-22). */

import type { Label } from './labels.ts';
import type { Report } from './review.svelte.ts';

/** The kinds that are worth a word, the best first. */
const PRAISED = ['brilliant', 'great', 'best', 'excellent', 'good'] as const satisfies readonly Label[];

export interface Highlight {
	kind: (typeof PRAISED)[number];
	moves: number;
	side: 'white' | 'black';
}

type Counts = Pick<Report, 'white' | 'black'>;

/**
 * The best kind of move that the player made, and how many of them. In other people's games, that of either side; if both
 * made such moves, of the one with more of them. `null` if there was none.
 */
export function highlightOf(report: Counts, mySide: 'white' | 'black' | null): Highlight | null {
	const sides = mySide ? [mySide] : (['white', 'black'] as const);
	for (const kind of PRAISED) {
		const [most] = sides
			.map((side) => ({
				kind,
				side,
				moves: report[side].counts.find(({ label }) => label === kind)?.moves ?? 0
			}))
			.toSorted((a, b) => b.moves - a.moves);
		if (most && most.moves > 0) return most;
	}
	return null;
}
