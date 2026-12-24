/** The outline of an arrow on the board. One unit is one square, and the board's top left corner is 0, 0. */

import type { Color, Square } from '#lib/chess/fen.ts';

type Point = readonly [x: number, y: number];

export interface ArrowShape {
	/** The line, to be drawn with a stroke as wide as the arrow. */
	shaft: string;
	/** The head, to be filled and drawn with a stroke of `rounding`, which makes its corners round. */
	head: string;
	rounding: number;
}

/** How wide the line of every arrow is, and how far its dark edge shows around it, in squares. */
export const ARROW_WIDTH = 0.14;
export const ARROW_EDGE = 0.018;
/** A circle around a square has the same edge. */
export const CIRCLE_RADIUS = 0.45;
export const CIRCLE_WIDTH = 0.06;

/** How far from the middle of a square an arrow begins, so that the piece on it can be seen, and ends. */
const START = 0.34;
const END = 0.06;
/** The head, compared with the width of the line. */
const HEAD_LENGTH = 2.2;
const HEAD_WIDTH = 3;
const ROUNDING = 0.8;
/** How far from the corner a knight's arrow begins to turn. */
const BEND = 0.22;

/** The middle of a square as the player sees the board. */
export function centreOf(square: Square, orientation: Color): Point {
	const [file, rank] = [square.charCodeAt(0) - 97, Number(square[1]) - 1];
	return orientation === 'w' ? [file + 0.5, 7.5 - rank] : [7.5 - file, rank + 0.5];
}

/** The point `distance` away from `from` in the direction of `to`. */
function towards(from: Point, to: Point, distance: number): Point {
	const share = distance / Math.hypot(to[0] - from[0], to[1] - from[1]);
	return [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
}

const written = (points: readonly Point[]): string =>
	points.map((point) => point.map((value) => +value.toFixed(3)).join(' ')).join(' L');

/**
 * The arrow from one square to another. A knight's goes as the knight does: two squares, then one to the side.
 * `width` is the width of the line.
 */
export function arrowShape(orig: Square, dest: Square, orientation: Color, width: number): ArrowShape {
	const [from, to] = [centreOf(orig, orientation), centreOf(dest, orientation)];
	const [across, down] = [Math.abs(to[0] - from[0]), Math.abs(to[1] - from[1])];
	const isKnight = across * down === 2;
	const corner: Point = down > across ? [from[0], to[1]] : [to[0], from[1]];
	const before = isKnight ? corner : from;

	const tip = towards(to, before, END);
	const base = towards(tip, before, HEAD_LENGTH * width);
	const [half, rounding] = [(HEAD_WIDTH * width) / 2, ROUNDING * width];

	// The stroke of the head adds half of `rounding` on every side, so the triangle inside is smaller by that.
	const [length, inset] = [HEAD_LENGTH * width, rounding / 2];
	const slope = Math.hypot(length, half) / half;
	const inner = towards(tip, before, inset * slope);
	const innerBase = towards(base, tip, inset);
	const innerHalf = (half * (length - inset * (1 + slope))) / length;
	const [x, y] = [(tip[0] - base[0]) / length, (tip[1] - base[1]) / length];
	const side = (sign: 1 | -1): Point => [
		innerBase[0] - sign * y * innerHalf,
		innerBase[1] + sign * x * innerHalf
	];

	const start = towards(from, isKnight ? corner : to, START);
	// The line ends inside the head, so that the two are one piece.
	const end = towards(base, tip, length / 3);
	const turn = isKnight
		? ` L${written([towards(corner, from, BEND)])} Q${written([corner])} ${written([towards(corner, to, BEND)])}`
		: '';
	return {
		shaft: `M${written([start])}${turn} L${written([end])}`,
		head: `M${written([inner, side(1), side(-1)])} Z`,
		rounding
	};
}
