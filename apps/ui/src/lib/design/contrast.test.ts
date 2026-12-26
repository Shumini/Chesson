// Checks the WCAG 2.2 contrast of the main colour token pairs in every theme defined in app.css, and of
// every board theme in the appearances that show it. Text needs 4.5:1 (7:1 in the high-contrast themes);
// UI boundaries such as input borders and the focus ring, chart marks, coordinates and the board's focus
// ring need 3:1 (4.5:1 in the high-contrast themes).
import {
	converter,
	differenceCiede2000,
	displayable,
	filterDeficiencyDeuter,
	filterDeficiencyProt,
	filterDeficiencyTrit,
	parse,
	wcagContrast,
	type Color,
	type Rgb
} from 'culori';
import { describe, expect, it } from 'vitest';
import { LABELS } from '#lib/review/labels.ts';
import { STAMPS } from '#lib/review/seals.ts';
import appCss from '../../app.css?raw';

const css = appCss.replace(/\/\*[\s\S]*?\*\//g, '');

function block(selector: string): Record<string, string> {
	const start = css.indexOf(`\n${selector} {`);
	if (start === -1) throw new Error(`No "${selector}" block in app.css`);
	const body = css.slice(css.indexOf('{', start) + 1, css.indexOf('}', start));
	const vars: Record<string, string> = {};
	for (const [, name, value] of body.matchAll(/--([\w-]+):\s*([^;]+);/g)) vars[name!] = value!.trim();
	return vars;
}

// Board themes (FR-UI-01): Tournament is also the :root default; the high-contrast appearance always
// shows the High contrast board.
const tournament = block(":root,\n[data-board='tournament']");
const contrastBoard = block("[data-board='contrast'],\n[data-contrast='more'] [data-board]");
const boards: Record<string, Record<string, string>> = {
	tournament,
	maple: { ...tournament, ...block("[data-board='maple']") },
	lagoon: { ...tournament, ...block("[data-board='lagoon']") },
	heather: { ...tournament, ...block("[data-board='heather']") },
	stone: { ...tournament, ...block("[data-board='stone']") },
	contrast: { ...tournament, ...contrastBoard }
};
const everyBoard = Object.keys(boards);

// Later blocks win, as in the cascade (the selectors in app.css appear in this order).
const root = block(':root');
const dark = block('.dark');
const hc = block("[data-contrast='more']");
const hcDark = block(".dark[data-contrast='more']");
const themes = {
	light: { vars: root, dark: false, text: 4.5, ui: 3, boards: everyBoard },
	dark: { vars: { ...root, ...dark }, dark: true, text: 4.5, ui: 3, boards: everyBoard },
	'high contrast': { vars: { ...root, ...hc }, dark: false, text: 7, ui: 4.5, boards: ['contrast'] },
	'high contrast dark': {
		vars: { ...root, ...dark, ...hc, ...hcDark },
		dark: true,
		text: 7,
		ui: 4.5,
		boards: ['contrast']
	}
};

const toRgb = converter('rgb');

/** Resolves `token` or `token/opacity` (as in `bg-primary/80`), composited over `under`. */
function resolve(vars: Record<string, string>, spec: string, under?: Rgb): Rgb {
	const [name, opacity] = spec.split('/');
	const raw = vars[name!];
	if (!raw) throw new Error(`Unknown token --${name}`);
	const color = toRgb(parse(raw) as Color);
	const alpha = (color.alpha ?? 1) * (opacity ? Number(opacity) / 100 : 1);
	if (alpha >= 1) return { ...color, alpha: 1 };
	if (!under) throw new Error(`--${name} is translucent; give the surface it sits on`);
	const mix = (a: number, b: number) => a * alpha + b * (1 - alpha);
	return { mode: 'rgb', r: mix(color.r, under.r), g: mix(color.g, under.g), b: mix(color.b, under.b) };
}

const surfaces = ['background', 'card', 'popover'];

/** The seals of the kinds of moves: the sign on each. They are pictures that have a name, so 3:1 is enough (WCAG 1.4.11). */
const seals: Record<string, 'white' | 'ivory'> = {
	brilliant: 'white',
	great: 'white',
	best: 'ivory',
	excellent: 'ivory',
	good: 'ivory',
	book: 'ivory',
	inaccuracy: 'ivory',
	mistake: 'ivory',
	miss: 'ivory',
	blunder: 'ivory'
};
const moveLabels = Object.keys(seals);

/** [foreground, background, surface under a translucent background]. */
type Pair = [string, string, string];
const on = (fg: string, bg: string): Pair => [fg, bg, 'background'];
/** A translucent background (`token/opacity`) is checked over every surface it can sit on. */
const overSurfaces = (fg: string, bg: string): Pair[] => surfaces.map((s): Pair => [fg, bg, s]);

/** Pairs that carry text, including the translucent hover and dark-mode fills the components use. */
const textPairs: Pair[] = [
	...surfaces.map((s) => on(`${s === 'background' ? '' : `${s}-`}foreground`, s)),
	on('primary-foreground', 'primary'),
	on('primary-foreground', 'primary-hover'),
	...surfaces.map((s) => on('primary-ink', s)),
	on('secondary-foreground', 'secondary'),
	...overSurfaces('secondary-foreground', 'secondary/80'),
	on('muted-foreground', 'muted'),
	on('muted-foreground', 'muted-raised'),
	...surfaces.map((s) => on('muted-foreground', s)),
	on('accent-foreground', 'accent'),
	...surfaces.map((s) => on('destructive', s)),
	...overSurfaces('destructive', 'destructive/10'),
	...overSurfaces('destructive', 'destructive/20'),
	on('background', 'foreground'),
	on('sidebar-foreground', 'sidebar'),
	on('muted-foreground', 'sidebar'),
	on('sidebar-accent-foreground', 'sidebar-accent'),
	on('sidebar-primary-foreground', 'sidebar-primary'),
	...moveLabels.flatMap((label) => surfaces.map((s) => on(`move-${label}`, s))),
	on('eval-black', 'eval-white'),
	on('eval-black', 'score-white'),
	...['face', 'face-hover', 'face-raised', 'face-raised-hover', 'tile'].map((face) => on('foreground', face)),
	...['won', 'lost', 'drawn'].flatMap((outcome) => [
		on('foreground', `outcome-${outcome}`),
		on('muted-foreground', `outcome-${outcome}`),
		on(`outcome-${outcome}-ink`, `outcome-${outcome}`)
	])
];

/** Fills that only light themes use (keyboard hints in tooltips). */
const lightTextPairs: Pair[] = [['background', 'background/20', 'foreground']];

/** Fills that only dark themes use (`dark:` variants in the components). */
const darkTextPairs: Pair[] = [
	...overSurfaces('foreground', 'muted/50'),
	['background', 'background/10', 'foreground']
];

/** Pairs for UI boundaries and graphics (WCAG 1.4.11). */
const uiPairs: Pair[] = [
	...[...surfaces, 'muted', 'muted-raised'].map((s) => on('input', s)),
	...surfaces.map((s) => on('ring', s)),
	on('sidebar-ring', 'sidebar'),
	...['background', 'card'].flatMap((s) => [1, 2, 3, 4, 5].map((n) => on(`chart-${n}`, s)))
];

/**
 * Squares the board's keyboard focus ring can sit on: both colours, plain or under the last-move
 * and selection highlight. [square, surface under a translucent square].
 */
const focusSquares: [string, string][] = [
	['board-light', 'background'],
	['board-dark', 'background'],
	['board-highlight', 'board-light'],
	['board-highlight', 'board-dark'],
	['board-selected', 'board-light'],
	['board-selected', 'board-dark']
];

/**
 * Squares a coordinate label can sit on, for each square colour: plain, or under the last-move or
 * selection highlight. [ink, square, surface under a translucent square, halo].
 */
const coordSquares: [string, string, string, string | undefined][] = [
	['board-coord-on-light', 'board-light', 'background', undefined],
	['board-coord-on-light', 'board-highlight', 'board-light', undefined],
	['board-coord-on-light', 'board-selected', 'board-light', undefined],
	['board-coord-on-dark', 'board-dark', 'background', 'board-coord-halo'],
	['board-coord-on-dark', 'board-highlight', 'board-dark', 'board-coord-halo'],
	['board-coord-on-dark', 'board-selected', 'board-dark', 'board-coord-halo']
];

/** Highlighted squares, where the High contrast board draws its ink ring. [square, surface]. */
const highlightedSquares: [string, string][] = [
	['board-highlight', 'board-light'],
	['board-highlight', 'board-dark'],
	['board-selected', 'board-light'],
	['board-selected', 'board-dark']
];

// Verifies: NFR-A11Y-01
describe.each(Object.entries(themes))('%s theme', (_name, theme) => {
	const ratio = (fg: string, bg: string, under: string) => {
		const back = resolve(theme.vars, bg, resolve(theme.vars, under));
		return wcagContrast(resolve(theme.vars, fg, back), back);
	};

	it('defines every colour inside the sRGB gamut', () => {
		const colours = Object.entries(theme.vars).filter(([, value]) => value.startsWith('oklch('));
		expect(colours.length).toBeGreaterThan(40);
		const outside = colours.filter(([, value]) => !displayable(parse(value) as Color)).map(([n]) => n);
		expect(outside).toEqual([]);
	});

	it.each([...textPairs, ...(theme.dark ? darkTextPairs : lightTextPairs)])(
		`text --%s on --%s (over --%s) reaches ${theme.text}:1`,
		(fg, bg, under) => {
			expect(ratio(fg, bg, under)).toBeGreaterThanOrEqual(theme.text);
		}
	);

	it.each(uiPairs)(`--%s against --%s (over --%s) reaches ${theme.ui}:1`, (fg, bg, under) => {
		expect(ratio(fg, bg, under)).toBeGreaterThanOrEqual(theme.ui);
	});

	// The sign says which kind it is, so it stands out from its wax. The wax or its darker face stands out from the page.
	// Verifies: FR-UI-03, FR-ACC-05
	it.each(Object.entries(seals))('the seal of a %s move can be read', (kind, sign) => {
		expect(ratio(`seal-${sign}`, `seal-${kind}-face`, 'background')).toBeGreaterThanOrEqual(3);
		for (const surface of surfaces) {
			const layers = [`seal-${kind}`, `seal-${kind}-face`, `seal-${sign}`];
			const best = Math.max(...layers.map((layer) => ratio(layer, surface, 'background')));
			expect(best).toBeGreaterThanOrEqual(3);
		}
	});

	// The focus ring is two-tone (WCAG technique C40): its outer ring and inner band are at least
	// 9:1 apart, so at least one of them contrasts with whatever square or piece is next to it.
	it('board focus ring and band are at least 9:1 apart', () => {
		expect(ratio('board-focus', 'board-focus-ring', 'background')).toBeGreaterThanOrEqual(9);
	});

	describe.each(theme.boards)('on the %s board', (board) => {
		const vars = { ...theme.vars, ...boards[board] };
		const boardRatio = (fg: string, bg: string, under: string) => {
			const back = resolve(vars, bg, resolve(vars, under));
			return wcagContrast(resolve(vars, fg, back), back);
		};

		it.each(focusSquares)(
			`board focus ring stands out on --%s (over --%s) at ${theme.ui}:1`,
			(square, under) => {
				const ring = boardRatio('board-focus', square, under);
				const band = boardRatio('board-focus-ring', square, under);
				expect(Math.max(ring, band)).toBeGreaterThanOrEqual(theme.ui);
			}
		);

		// The arrow of the best move or of a threat: it or its edge stands out from the square under it. The others are
		// weaker on purpose, and the panel names them all.
		it.each([
			['board-arrow-best', 'board-light'],
			['board-arrow-best', 'board-dark'],
			['board-arrow-threat', 'board-light'],
			['board-arrow-threat', 'board-dark']
		])(`--%s on --%s reaches ${theme.ui}:1`, (arrow, square) => {
			const opacity = 100 * Number(vars['board-arrow-opacity']);
			const ratios = [arrow, `${arrow}-edge`].map((colour) =>
				boardRatio(`${colour}/${opacity}`, square, 'background')
			);
			expect(Math.max(...ratios)).toBeGreaterThanOrEqual(theme.ui);
		});

		// Verifies: FR-ACC-05
		it.each(['board-arrow-best', 'board-arrow-threat'])(
			'--%s is darker than the other arrows, so they differ without colour too',
			(arrow) => {
				const lightness = (token: string) => converter('oklch')(parse(vars[token]!) as Color)!.l;
				expect(lightness('board-arrow-other') - lightness(arrow)).toBeGreaterThanOrEqual(0.1);
			}
		);

		// Coordinates are board graphics (art direction), so they need the UI ratio. Where the label has
		// an opaque halo, the halo is what the label is read against (WCAG 1.4.3 understanding: outlined
		// text is measured against its outline), and the halo itself must stand out from the square.
		it.each(coordSquares)(
			`coordinate --%s on --%s (over --%s) reaches ${theme.ui}:1`,
			(ink, square, under, halo) => {
				const haloColour = halo ? toRgb(parse(vars[halo] ?? 'transparent') as Color) : undefined;
				const backing = haloColour && (haloColour.alpha ?? 1) >= 1 ? halo! : square;
				const surface = backing === square ? under : 'background';
				expect(boardRatio(ink, backing, surface)).toBeGreaterThanOrEqual(theme.ui);
			}
		);
	});
});

// Verifies: FR-UI-01
describe.each(Object.entries(boards))('%s board', (name, vars) => {
	const rgb = (token: string) => toRgb(parse(vars[token]!) as Color);
	const chroma = (token: string) => converter('oklch')(parse(vars[token]!) as Color)?.c ?? 0;

	it('keeps its squares 2.3:1 to 3.2:1 apart (High contrast 4.5:1 or more)', () => {
		const ratio = wcagContrast(rgb('board-light'), rgb('board-dark'));
		if (name === 'contrast') expect(ratio).toBeGreaterThanOrEqual(4.5);
		else {
			expect(ratio).toBeGreaterThanOrEqual(2.3);
			expect(ratio).toBeLessThanOrEqual(3.2);
		}
	});

	it('keeps square chroma at 0.11 or less', () => {
		expect(chroma('board-light')).toBeLessThanOrEqual(0.11);
		expect(chroma('board-dark')).toBeLessThanOrEqual(0.11);
	});

	it('defines every board token inside the sRGB gamut', () => {
		const outside = Object.entries(vars)
			.filter(([, value]) => value.startsWith('oklch(') && !displayable(parse(value) as Color))
			.map(([token]) => token);
		expect(outside).toEqual([]);
	});

	// Verifies: FR-ACC-05
	it.runIf(name === 'contrast').each(highlightedSquares)(
		'rings highlighted squares (--%s over --%s) at 3:1 or more',
		(square, under) => {
			const back = resolve(vars, square, resolve(vars, under));
			expect(wcagContrast(rgb('board-highlight-ring'), back)).toBeGreaterThanOrEqual(3);
		}
	);

	// Legal-move dots and capture rings are graphics a player needs (WCAG 2.2 SC 1.4.11).
	// Verifies: NFR-A11Y-01
	it
		.runIf(name === 'contrast')
		.each(
			['board-hint', 'board-capture'].flatMap((mark) =>
				[['board-light'], ['board-dark'], ...highlightedSquares].map((square) => [mark, ...square])
			)
		)('draws --%s at 3:1 or more on --%s (over --%s)', (mark, square, under) => {
		const back = under ? resolve(vars, square!, resolve(vars, under)) : resolve(vars, square!);
		expect(wcagContrast(resolve(vars, mark!, back), back)).toBeGreaterThanOrEqual(3);
	});
});

// Verifies: NFR-A11Y-04
describe('for players who see colours differently', () => {
	const kinds = {
		protanopia: filterDeficiencyProt(1),
		deuteranopia: filterDeficiencyDeuter(1),
		tritanopia: filterDeficiencyTrit(1)
	};
	/** Two colours that differ by this much are never taken for each other, also far apart. 100 is black and white. */
	const FAR_APART = 25;

	describe.each(Object.entries(kinds))('with %s', (_name, seen) => {
		it.each(Object.entries(themes))(
			'the evaluation bar and the arrows differ in the %s theme',
			(_, theme) => {
				for (const board of theme.boards) {
					const vars: Record<string, string> = { ...theme.vars, ...boards[board] };
					const colour = (token: string) => seen(parse(vars[token]!) as Color);
					const difference = (one: string, other: string) =>
						differenceCiede2000()(colour(one), colour(other));
					for (const [one, other] of [
						['eval-white', 'eval-black'],
						['board-arrow-best', 'board-arrow-threat'],
						['board-arrow-best', 'board-arrow-other'],
						['board-arrow-threat', 'board-arrow-other']
					] as const) {
						expect(difference(one, other), `${one} and ${other} on ${board}`).toBeGreaterThan(FAR_APART);
					}
				}
			}
		);
	});

	// Ten colours can't all stay apart, such as those of Excellent and Mistake for some. The signs do.
	it('every kind of move has a sign and a name of its own', () => {
		const signs = Object.values(STAMPS).map((stamp) => JSON.stringify(stamp));
		expect(new Set(signs).size).toBe(Object.keys(LABELS).length);
		expect(new Set(Object.values(LABELS)).size).toBe(signs.length);
	});
});
