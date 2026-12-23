/** A picture of the board as a file (FR-REV-20): its squares, coordinates, last move, arrows and pieces. */

import type { DrawShape } from '@lichess-org/chessground/draw';
import { isSquare, orderedSquares, piecesFromFen, type Color, type Square } from '#lib/chess/fen.ts';
import { m } from '#lib/paraglide/messages.js';
import { arrowShape } from './arrow-shape.ts';
import {
	brushOf,
	DEFAULT_PALETTE,
	DEFAULT_PIECE_SET,
	pieceImage,
	squareTone,
	type PieceRole
} from './theme.ts';

/** The side of the PNG in pixels. */
const PNG_SIZE = 1200;

export interface Scene {
	fen: string;
	orientation: Color;
	lastMove: { from: string; to: string } | null;
	shapes: readonly DrawShape[];
}

/** What the board looks like now. */
export interface Look {
	light: string;
	dark: string;
	coordOnLight: string;
	coordOnDark: string;
	highlight: string;
	/** The fonts of the coordinates, the best one first. */
	font: string;
	/** The colour of a CSS colour or variable, as other programs can read it. */
	color: (css: string) => string;
	/** The SVG of a piece. */
	piece: (color: Color, role: PieceRole) => string;
}

/** An element of an SVG file. */
function tag(name: string, attributes: Record<string, string | number>, content = ''): string {
	const written = Object.entries(attributes).map(
		([key, value]) => ` ${key}="${String(value).replaceAll('&', '&amp;').replaceAll('"', '&quot;')}"`
	);
	return `<${name}${written.join('')}>${content}</${name}>`;
}

/** The board as SVG, 8 units wide. Everything is inside it, so that it can be opened anywhere. */
export function drawBoard({ fen, orientation, lastMove, shapes }: Scene, look: Look): string {
	const squares = orderedSquares(orientation);
	const pieces = piecesFromFen(fen);
	const parts: string[] = [];
	const at = (i: number) => ({ x: i % 8, y: Math.floor(i / 8) });
	squares.forEach((square, i) => {
		const { x, y } = at(i);
		const isLight = squareTone(square) === 'light';
		const rect = (fill: string) => tag('rect', { x, y, width: 1, height: 1, fill });
		parts.push(rect(isLight ? look.light : look.dark));
		if (square === lastMove?.from || square === lastMove?.to) parts.push(rect(look.highlight));
		const fill = isLight ? look.coordOnLight : look.coordOnDark;
		const label = (dx: number, dy: number, text: string) => tag('text', { x: x + dx, y: y + dy, fill }, text);
		if (x === 0) parts.push(label(0.06, 0.22, square[1]!));
		if (y === 7) parts.push(label(0.06, 0.92, square[0]!));
	});
	squares.forEach((square, i) => {
		const piece = pieces.get(square);
		if (!piece) return;
		const svg = look.piece(piece.color, piece.role.toLowerCase() as PieceRole);
		const [, viewBox = '', content = ''] =
			/^[^]*?<svg[^>]*?viewBox="([^"]*)"[^>]*>([^]*)<\/svg>/.exec(svg) ?? [];
		parts.push(tag('svg', { ...at(i), width: 1, height: 1, viewBox }, content));
	});
	for (const { orig, dest, brush } of shapes) {
		if (!dest || !brush || !isSquare(orig) || !isSquare(dest)) continue;
		const { color, opacity, width } = brushOf(brush);
		const { shaft, head, rounding } = arrowShape(orig as Square, dest as Square, orientation, width);
		const ink = look.color(color);
		const line = { d: shaft, fill: 'none', 'stroke-width': width, 'stroke-linecap': 'round' };
		const tip = { d: head, fill: ink, 'stroke-width': rounding };
		parts.push(
			tag('g', { stroke: ink, 'stroke-linejoin': 'round', opacity }, tag('path', line) + tag('path', tip))
		);
	}
	return tag(
		'svg',
		{
			xmlns: 'http://www.w3.org/2000/svg',
			viewBox: '0 0 8 8',
			width: PNG_SIZE,
			height: PNG_SIZE,
			'font-family': look.font,
			'font-size': 0.19,
			'font-weight': 700
		},
		parts.join('')
	);
}

/** Turns the colours of the stylesheet into ones that every program reads. */
function colorReader(element: Element): (css: string) => string {
	const context = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
	const style = getComputedStyle(element);
	return (css) => {
		const name = /^var\((--[\w-]+)\)$/.exec(css)?.[1];
		context.clearRect(0, 0, 1, 1);
		context.fillStyle = name ? style.getPropertyValue(name).trim() : css;
		context.fillRect(0, 0, 1, 1);
		const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
		return `rgba(${r}, ${g}, ${b}, ${(a! / 255).toFixed(2)})`;
	};
}

/** The SVG of this scene with the look that the board on the page has. */
export async function boardSvg(scene: Scene, board: Element): Promise<string> {
	const color = colorReader(board);
	const files = new Map<string, string>();
	const keys = new Set(Array.from(piecesFromFen(scene.fen).values(), ({ color, role }) => `${color}${role}`));
	await Promise.all(
		Array.from(keys, async (key) => {
			const [side, role] = [key[0] as Color, key[1]!.toLowerCase() as PieceRole];
			const file = await fetch(pieceImage(DEFAULT_PIECE_SET, DEFAULT_PALETTE, side, role));
			files.set(`${side}${role}`, await file.text());
		})
	);
	return drawBoard(scene, {
		light: color('var(--board-light)'),
		dark: color('var(--board-dark)'),
		coordOnLight: color('var(--board-coord-on-light)'),
		coordOnDark: color('var(--board-coord-on-dark)'),
		highlight: color('var(--board-highlight)'),
		font: getComputedStyle(board).fontFamily,
		color,
		piece: (side, role) => files.get(`${side}${role}`) ?? ''
	});
}

/** The same picture as PNG. */
export async function svgToPng(svg: string): Promise<Uint8Array> {
	const image = new Image(PNG_SIZE, PNG_SIZE);
	image.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
	await image.decode();
	const canvas = document.createElement('canvas');
	canvas.width = canvas.height = PNG_SIZE;
	canvas.getContext('2d')!.drawImage(image, 0, 0, PNG_SIZE, PNG_SIZE);
	const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
	if (!blob) throw new Error(m.review_picture_failed());
	return new Uint8Array(await blob.arrayBuffer());
}
