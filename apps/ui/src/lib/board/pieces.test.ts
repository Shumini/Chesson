// Checks the piece sets the board ships and the rules for drawing them (FR-UI-05, NFR-LEG-02).
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	DEFAULT_BOARD_THEME,
	DEFAULT_PALETTE,
	DEFAULT_PIECE_SET,
	PIECE_PALETTES,
	PIECE_SETS,
	motionDuration,
	pieceImage,
	squareTone,
	type PieceRole
} from '#lib/board/theme.ts';

const STATIC = fileURLToPath(new URL('../../../static', import.meta.url));
// Read from disk: Vitest's CSS handling empties stylesheets other than app.css.
const css = (name: string) => readFileSync(fileURLToPath(new URL(name, import.meta.url)), 'utf8');
const chessboardCss = css('chessboard.css');
const cburnettCss = css('pieces-cburnett.css');
const chessonCss = css('pieces-chesson-regular.css');
const ROLES: PieceRole[] = ['p', 'n', 'b', 'r', 'q', 'k'];
const ROLE_NAMES = ['pawn', 'knight', 'bishop', 'rook', 'queen', 'king'];
const staticFile = (url: string) => `${STATIC}${url}`;

/** Every `selector { body }` rule of a stylesheet, comments removed. */
function rules(css: string): { selector: string; body: string }[] {
	const plain = css.replace(/\/\*[\s\S]*?\*\//g, '');
	return [...plain.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector, body]) => ({
		selector: selector!.trim(),
		body: body!
	}));
}

// Verifies: FR-UI-05
describe('piece sets', () => {
	it('default to Chesson Regular in Ivory and walnut on the Tournament board', () => {
		expect(DEFAULT_PIECE_SET).toBe('chesson-regular');
		expect(DEFAULT_PALETTE).toBe('ivory-walnut');
		expect(DEFAULT_BOARD_THEME).toBe('tournament');
	});

	it.each(PIECE_SETS.flatMap((set) => PIECE_PALETTES.map((palette) => [set, palette] as const)))(
		'%s in %s ships all twelve pieces',
		(set, palette) => {
			for (const color of ['w', 'b'] as const)
				for (const role of ROLES)
					expect(existsSync(staticFile(pieceImage(set, palette, color, role)))).toBe(true);
		}
	);

	it.each(PIECE_PALETTES)('Chesson Regular in %s has its colours written in', (palette) => {
		for (const color of ['w', 'b'] as const)
			for (const role of ROLES) {
				const svg = readFileSync(staticFile(pieceImage('chesson-regular', palette, color, role)), 'utf8');
				// A background image cannot read CSS variables, and the cast shadow is drawn by the board.
				expect(svg).not.toContain('var(');
				expect(svg).not.toContain('--cast');
			}
	});

	// Squares of 32 px and less take the small size, which the file itself picks by the width it is shown at.
	it.each(PIECE_PALETTES)('Chesson Regular in %s has a small size without fine lines', (palette) => {
		for (const color of ['w', 'b'] as const)
			for (const role of ROLES) {
				const svg = readFileSync(staticFile(pieceImage('chesson-regular', palette, color, role)), 'utf8');
				expect(svg).toContain('@media (max-width:32px){.regular{display:none}.small{display:inline}}');
				const small = /<g class="small" display="none">(.*?)<\/g>/.exec(svg)?.[1] ?? '';
				expect(small).toContain('<path');
				// The lines between the parts of the regular size are strokes.
				expect(small).not.toContain('stroke');
				expect(svg.replace(small, '')).toContain('stroke');
			}
	});

	it('has no cast shadow at the small size', () => {
		for (const name of ROLE_NAMES)
			for (const file of [`${name}.svg`, `${name}-lifted.svg`])
				expect(readFileSync(staticFile(`/pieces/chesson-regular/cast/${file}`), 'utf8')).toContain(
					'<style>@media (max-width:32px){path{display:none}}</style>'
				);
	});

	it('has a cast shadow at rest and lifted for every piece', () => {
		for (const name of ROLE_NAMES) {
			for (const file of [`${name}.svg`, `${name}-lifted.svg`]) {
				expect(existsSync(staticFile(`/pieces/chesson-regular/cast/${file}`))).toBe(true);
				expect(chessonCss).toContain(`/pieces/chesson-regular/cast/${file}`);
			}
		}
	});

	it('styles every piece of every palette', () => {
		for (const palette of PIECE_PALETTES)
			for (const color of ['w', 'b'] as const)
				for (const role of ROLES)
					expect(chessonCss).toContain(pieceImage('chesson-regular', palette, color, role));
	});

	// Filters and box shadows on moving pieces cost a repaint per frame; the depth is baked in instead.
	it('applies no filter or box-shadow to piece elements', () => {
		const pieceRules = [chessboardCss, cburnettCss, chessonCss]
			.flatMap(rules)
			.filter(({ selector }) => /\bpiece\b/.test(selector));
		expect(pieceRules.length).toBeGreaterThan(0);
		const offending = pieceRules.filter(({ body }) =>
			/(^|[\s;])(filter|box-shadow|backdrop-filter)\s*:/.test(body)
		);
		expect(offending).toEqual([]);
	});
});

// Verifies: NFR-LEG-02
describe('shipped piece sets', () => {
	it('include no NonCommercial Lichess set', () => {
		// Only our own set and cburnett (GPL-2.0-or-later) are referenced by the board.
		const sets = new Set(
			[...(cburnettCss + chessonCss).matchAll(/\/pieces\/([\w-]+)\//g)].map(([, set]) => set)
		);
		expect([...sets].sort()).toEqual(['cburnett', 'chesson-regular']);
	});
});

// Verifies: FR-UI-05
describe('squareTone', () => {
	it.each([
		['a1', 'dark'],
		['h1', 'light'],
		['a8', 'light'],
		['h8', 'dark'],
		['e4', 'light'],
		['d4', 'dark']
	])('%s is %s', (square, tone) => {
		expect(squareTone(square)).toBe(tone);
	});
});

// Verifies: FR-UI-07
describe('motionDuration', () => {
	afterEach(() => {
		vi.unstubAllGlobals();
		vi.restoreAllMocks();
	});

	const withToken = (value: string) =>
		vi.stubGlobal('getComputedStyle', () => ({ getPropertyValue: () => value }));
	const element = {} as Element;

	it.each([
		['150ms', 150],
		[' 150ms ', 150],
		['0.2s', 200],
		['.15s', 150]
	])('reads %j as %d ms', (value, ms) => {
		withToken(value);
		expect(motionDuration(element, '--duration-piece')).toBe(ms);
	});

	it.each([[''], ['var(--missing)'], ['fast']])('falls back to 0 (no animation) for %j', (value) => {
		withToken(value);
		vi.spyOn(console, 'warn').mockImplementation(() => {});
		expect(motionDuration(element, '--duration-piece')).toBe(0);
	});
});
