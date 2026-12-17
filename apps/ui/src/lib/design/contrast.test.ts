// Checks the WCAG 2.2 contrast of the main colour token pairs in every theme defined in app.css.
// Text needs 4.5:1 (7:1 in the high-contrast themes); UI boundaries such as input borders and the
// focus ring, chart marks and board squares need 3:1 (4.5:1 in the high-contrast themes).
import { converter, displayable, parse, wcagContrast, type Color, type Rgb } from 'culori';
import { describe, expect, it } from 'vitest';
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

// Later blocks win, as in the cascade (the selectors in app.css appear in this order).
const root = block(':root');
const dark = block('.dark');
const hc = block("[data-contrast='more']");
const hcDark = block(".dark[data-contrast='more']");
const themes = {
	light: { vars: root, text: 4.5, ui: 3 },
	dark: { vars: { ...root, ...dark }, text: 4.5, ui: 3 },
	'high contrast': { vars: { ...root, ...hc }, text: 7, ui: 4.5 },
	'high contrast dark': { vars: { ...root, ...dark, ...hc, ...hcDark }, text: 7, ui: 4.5 }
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
const moveLabels = ['best', 'excellent', 'good', 'inaccuracy', 'mistake', 'blunder'];

/** [foreground, background] pairs that carry text. A translucent background sits on `background`. */
const textPairs: [string, string][] = [
	...surfaces.map((s): [string, string] => [`${s === 'background' ? '' : `${s}-`}foreground`, s]),
	['primary-foreground', 'primary'],
	['primary-foreground', 'primary/90'],
	['primary', 'background'],
	['secondary-foreground', 'secondary'],
	['secondary-foreground', 'secondary/80'],
	['muted-foreground', 'muted'],
	...surfaces.map((s): [string, string] => ['muted-foreground', s]),
	['accent-foreground', 'accent'],
	['destructive', 'background'],
	['destructive', 'card'],
	['destructive', 'destructive/10'],
	['destructive', 'destructive/20'],
	['background', 'foreground'],
	['sidebar-foreground', 'sidebar'],
	['muted-foreground', 'sidebar'],
	['sidebar-accent-foreground', 'sidebar-accent'],
	['sidebar-primary-foreground', 'sidebar-primary'],
	...moveLabels.flatMap((label) => surfaces.map((s): [string, string] => [`move-${label}`, s])),
	['eval-black', 'eval-white']
];

/** [mark, surface] pairs for UI boundaries and graphics (WCAG 1.4.11). */
const uiPairs: [string, string][] = [
	...surfaces.map((s): [string, string] => ['input', s]),
	...surfaces.map((s): [string, string] => ['ring', s]),
	['sidebar-ring', 'sidebar'],
	['board-dark', 'board-light'],
	...[1, 2, 3, 4, 5].map((n): [string, string] => [`chart-${n}`, 'background'])
];

describe.each(Object.entries(themes))('%s theme', (_name, theme) => {
	const page = resolve(theme.vars, 'background');
	const ratio = (fg: string, bg: string) => {
		const back = resolve(theme.vars, bg, page);
		return wcagContrast(resolve(theme.vars, fg, back), back);
	};

	it('defines every colour inside the sRGB gamut', () => {
		const colours = Object.entries(theme.vars).filter(([, value]) => value.startsWith('oklch('));
		expect(colours.length).toBeGreaterThan(40);
		const outside = colours.filter(([, value]) => !displayable(parse(value) as Color)).map(([n]) => n);
		expect(outside).toEqual([]);
	});

	it.each(textPairs)(`text --%s on --%s reaches ${theme.text}:1`, (fg, bg) => {
		expect(ratio(fg, bg)).toBeGreaterThanOrEqual(theme.text);
	});

	it.each(uiPairs)(`--%s against --%s reaches ${theme.ui}:1`, (fg, bg) => {
		expect(ratio(fg, bg)).toBeGreaterThanOrEqual(theme.ui);
	});
});
