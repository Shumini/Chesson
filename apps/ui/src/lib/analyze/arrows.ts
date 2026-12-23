/** The engine's lines as arrows on the board (FR-ANA-06). */

import type { DrawShape } from '@lichess-org/chessground/draw';
import type { LineDto } from '#lib/bindings.ts';
import { isSquare } from '#lib/chess/fen.ts';

/** One arrow for each first move, the best one the widest. Threats are red. */
export function arrowsOf(lines: readonly Pick<LineDto, 'first'>[], isThreat: boolean): DrawShape[] {
	const drawn = new Set<string>();
	return lines.flatMap(({ first }, i) => {
		const [orig, dest] = [first.slice(0, 2), first.slice(2, 4)];
		// Several promotions are the same arrow.
		if (!isSquare(orig) || !isSquare(dest) || drawn.has(orig + dest)) return [];
		drawn.add(orig + dest);
		const brush = isThreat ? (i === 0 ? 'threat' : 'otherThreat') : i === 0 ? 'best' : 'other';
		return [{ orig, dest, brush }];
	});
}
