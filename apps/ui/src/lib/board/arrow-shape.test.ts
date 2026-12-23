import { describe, expect, it } from 'vitest';
import { orderedSquares, type Square } from '#lib/chess/fen.ts';
import { ARROW_WIDTH, arrowShape, centreOf } from './arrow-shape.ts';

/** Every point of a path, the control point of a curve too. */
const pointsOf = (path: string): number[][] =>
	Array.from(path.matchAll(/(-?[\d.]+) (-?[\d.]+)/g), ([, x, y]) => [Number(x), Number(y)]);

const SQUARES = orderedSquares('w');

// Verifies: FR-APP-16, FR-ANA-06
describe('arrows', () => {
	it('knows where the squares are, also on a flipped board', () => {
		expect(centreOf('a1', 'w')).toEqual([0.5, 7.5]);
		expect(centreOf('h8', 'w')).toEqual([7.5, 0.5]);
		expect(centreOf('a1', 'b')).toEqual([7.5, 0.5]);
	});

	it('goes straight from one square to the other', () => {
		const { shaft, head } = arrowShape('e2', 'e4', 'w', ARROW_WIDTH);
		expect(shaft).not.toContain('Q');
		for (const [x] of pointsOf(shaft)) expect(x).toBe(4.5);
		// The tip of the head is the point that is furthest up, just short of the middle of e4.
		const top = Math.min(...pointsOf(head).map(([, y]) => y!));
		expect(top).toBeGreaterThan(4.5);
		expect(top).toBeLessThan(4.7);
	});

	it.each([
		['g1', 'f3', 'w', [6.5, 5.5]],
		['b8', 'd7', 'w', [3.5, 0.5]],
		['g1', 'f3', 'b', [1.5, 2.5]]
	] as const)('goes as the knight does from %s to %s, seen by %s', (orig, dest, orientation, corner) => {
		const { shaft } = arrowShape(orig, dest, orientation, ARROW_WIDTH);
		const [, , control] = pointsOf(shaft);
		expect(control).toEqual(corner);
	});

	it('is one piece between any two squares: the line ends inside the head', () => {
		for (const orig of SQUARES) {
			for (const dest of SQUARES) {
				if (orig === dest) continue;
				const { shaft, head } = arrowShape(orig, dest, 'w', ARROW_WIDTH);
				const [px, py] = pointsOf(shaft).at(-1)!;
				const corners = pointsOf(head);
				const sides = corners.map(([ax, ay], i) => {
					const [bx, by] = corners[(i + 1) % 3]!;
					return Math.sign((bx! - ax!) * (py! - ay!) - (by! - ay!) * (px! - ax!));
				});
				expect(new Set(sides).size, `${orig}${dest}`).toBe(1);
			}
		}
	});

	it('stays on the board', () => {
		const all = (['a1', 'h8', 'a8', 'h1'] as Square[]).flatMap((dest) =>
			SQUARES.filter((orig) => orig !== dest).flatMap((orig) => {
				const { shaft, head } = arrowShape(orig, dest, 'w', ARROW_WIDTH);
				return [...pointsOf(shaft), ...pointsOf(head)].flat();
			})
		);
		expect(Math.min(...all)).toBeGreaterThan(0);
		expect(Math.max(...all)).toBeLessThan(8);
	});
});
