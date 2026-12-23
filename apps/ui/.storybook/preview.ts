import type { Decorator, Preview } from '@storybook/sveltekit';
import { configure } from 'storybook/test';
import '../src/app.css';
import { boardLook, DEFAULT_LOOK } from '../src/lib/board/look.svelte.ts';
import { appearance } from '../src/lib/design/appearance.svelte.ts';
import { ENGINE_VIEW, remembered } from '../src/lib/layout/remembered.svelte.ts';
import { DEFAULT_SOUNDS, sounds } from '../src/lib/sounds/sounds.svelte.ts';
import { expectNothingCutOff } from './cut-off.ts';
import { direction } from './direction.svelte.ts';
import { expectMirrored } from './mirrored.ts';
import { expectNoMotion } from './motion.ts';
import { expectTargetSizes } from './target-size.ts';
import ThemeDecorator from './ThemeDecorator.svelte';

// How long `waitFor` and `findBy…` wait at most; the default is one second. On a slow computer, such as a busy CI
// machine, the first dialog that closes takes longer than that. A wait still ends as soon as its check passes.
configure({ asyncUtilTimeout: 5000 });

const themes = {
	light: { title: 'Light', dark: false, contrast: false },
	dark: { title: 'Dark', dark: true, contrast: false },
	'high-contrast': { title: 'High contrast', dark: false, contrast: true },
	'high-contrast-dark': { title: 'High contrast dark', dark: true, contrast: true }
} as const;

type Theme = keyof typeof themes;

function isTheme(value: unknown): value is Theme {
	return typeof value === 'string' && Object.hasOwn(themes, value);
}

const withTheme: Decorator = (_story, context) => {
	const theme = themes[isTheme(context.globals.theme) ? context.globals.theme : 'light'];
	return { Component: ThemeDecorator, props: { dark: theme.dark, contrast: theme.contrast } };
};

// `pnpm test:storybook` runs every story once per theme; see the storybook projects in
// vite.config.ts.
const initialTheme: Theme = isTheme(import.meta.env.VITE_STORYBOOK_THEME)
	? import.meta.env.VITE_STORYBOOK_THEME
	: 'light';

/** The run in which every text is 40% longer, at the normal text size (NFR-I18N-04). */
const longTexts = import.meta.env.VITE_STORYBOOK_LONG_TEXTS === 'true';

/** The colours don't matter to the mirrored layout, so one theme checks it. */
const checksMirror = import.meta.env.VITE_STORYBOOK_THEME === 'light';

const preview: Preview = {
	globalTypes: {
		theme: {
			description: 'Colour theme',
			toolbar: {
				title: 'Theme',
				icon: 'contrast',
				items: Object.entries(themes).map(([value, { title }]) => ({ value, title })),
				dynamicTitle: true
			}
		},
		direction: {
			description: 'Direction of the text',
			toolbar: {
				title: 'Direction',
				icon: 'transfer',
				items: [
					{ value: 'ltr', title: 'Left to right' },
					{ value: 'rtl', title: 'Right to left' }
				],
				dynamicTitle: true
			}
		}
	},
	initialGlobals: { theme: initialTheme, direction: 'ltr' },
	decorators: [withTheme],
	// Each story starts like a new app. Stories that run side by side share the browser's storage.
	beforeEach: ({ globals, parameters }) => {
		direction.current = globals.direction === 'rtl' ? 'rtl' : 'ltr';
		remembered.panel = null;
		remembered.engine = ENGINE_VIEW;
		boardLook.change(DEFAULT_LOOK);
		appearance.theme = 'system';
		sounds.change(DEFAULT_SOUNDS);
		// `parameters: { textSize: 200 }` draws a story as with that text size in Settings, in percent.
		const textSize = longTexts ? 100 : ((parameters.textSize as number | undefined) ?? 100);
		document.documentElement.style.fontSize = `${textSize}%`;
	},
	// Verifies: FR-UI-07, NFR-A11Y-05, NFR-A11Y-06, NFR-I18N-04
	afterEach: async ({ parameters }) => {
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) await expectNoMotion();
		await expectTargetSizes();
		if (parameters.textSize !== undefined) await expectNothingCutOff();
		if (checksMirror) await expectMirrored();
	},
	parameters: {
		layout: 'centered',
		controls: { expanded: true },
		// Any axe violation fails the story's test, in the Vitest run and in CI.
		a11y: { test: 'error' }
	}
};

export default preview;
