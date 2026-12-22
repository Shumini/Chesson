import type { Decorator, Preview } from '@storybook/sveltekit';
import '../src/app.css';
import { remembered } from '../src/lib/layout/remembered.svelte.ts';
import { expectTargetSizes } from './target-size.ts';
import ThemeDecorator from './ThemeDecorator.svelte';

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
		}
	},
	initialGlobals: { theme: initialTheme },
	decorators: [withTheme],
	// Each story starts like a new app. Stories that run side by side share the browser's storage.
	beforeEach: () => {
		remembered.panel = null;
	},
	// Verifies: NFR-A11Y-06
	afterEach: expectTargetSizes,
	parameters: {
		layout: 'centered',
		controls: { expanded: true },
		// Any axe violation fails the story's test, in the Vitest run and in CI.
		a11y: { test: 'error' }
	}
};

export default preview;
