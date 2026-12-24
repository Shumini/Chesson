/** What a move leads to, on the board (FR-REV-24): the same as the explanation says in words. */

import type { DrawShape } from '@lichess-org/chessground/draw';
import { isSquare } from '#lib/chess/fen.ts';
import type { Explanation } from './explain.ts';

/** In the colour of a threat. */
const brush = 'threat';

/**
 * The other side's best answer as an arrow, and a circle around each piece that it goes for. `answer` is that move, from
 * square to square. Nothing where the explanation is about a better move, and not about what happens now.
 */
export function consequenceOf(explanation: Explanation, answer: string | undefined): DrawShape[] {
	if (explanation.kind === 'misses' || explanation.kind === 'missesMate' || answer === undefined) return [];
	const [orig, dest] = [answer.slice(0, 2), answer.slice(2, 4)];
	if (!isSquare(orig) || !isSquare(dest)) return [];
	const aims = new Set(explanation.kind === 'allows' ? aimsOf(explanation) : []);
	// The arrow points at this one already.
	aims.delete(dest);
	return [...[...aims].filter(isSquare).map((orig) => ({ orig, brush })), { orig, dest, brush }];
}

function aimsOf({ tactic, gain }: Extract<Explanation, { kind: 'allows' }>): string[] {
	if (tactic) return tactic.targets.map(({ square }) => square);
	return gain.kind === 'piece' && gain.square !== null ? [gain.square] : [];
}
