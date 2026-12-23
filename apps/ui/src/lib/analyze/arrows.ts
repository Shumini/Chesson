/** The engine's lines as arrows on the board (FR-ANA-06). */

import type { DrawShape } from '@lichess-org/chessground/draw';
import type { LineDto } from '#lib/bindings.ts';
import { isSquare } from '#lib/chess/fen.ts';

/**
 * One arrow for each first move. The best move, or the worst threat, has a colour of its own and comes last: arrows are
 * drawn in this order, so that no other one covers it where two moves share a line.
 */
export function arrowsOf(lines: readonly Pick<LineDto, 'first'>[], isThreat: boolean): DrawShape[] {
	const drawn = new Set<string>();
	const arrows = lines.flatMap(({ first }, i) => {
		const [orig, dest] = [first.slice(0, 2), first.slice(2, 4)];
		// Several promotions are the same arrow.
		if (!isSquare(orig) || !isSquare(dest) || drawn.has(orig + dest)) return [];
		drawn.add(orig + dest);
		const brush = i > 0 ? 'other' : isThreat ? 'threat' : 'best';
		return [{ orig, dest, brush }];
	});
	return arrows.reverse();
}
