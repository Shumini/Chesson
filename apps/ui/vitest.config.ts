import { fileURLToPath } from 'node:url';
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin';
import { playwright } from '@vitest/browser-playwright';
import { defineConfig, mergeConfig, type TestProjectInlineConfiguration } from 'vitest/config';
import { longTexts } from './.storybook/long-texts.ts';
import viteConfig from './vite.config.ts';

// Stories run once per theme so that axe checks colour contrast in each of them.
const storybookThemes = ['light', 'dark', 'high-contrast', 'high-contrast-dark'];

// CI installs Playwright's Chromium; locally, CHROME_PATH can point at an installed Chrome instead.
const chromePath = process.env.CHROME_PATH;

interface StorybookProject {
	theme: string;
	/** Runs the stories as on a touch screen, except those tagged `pointer`. */
	touch?: boolean;
	/** Runs every screen and window (those tagged `screen`) with texts that are 40% longer. */
	long?: boolean;
	/** Runs the stories in WebKit, which draws the app on macOS, iOS and Linux, instead of Chromium. */
	webkit?: boolean;
}

const storybookProject = ({
	theme,
	touch = false,
	long = false,
	webkit = false
}: StorybookProject): TestProjectInlineConfiguration => ({
	extends: true,
	plugins: [
		storybookTest({
			configDir: fileURLToPath(new URL('.storybook', import.meta.url)),
			tags: { ...(long && { include: ['screen'] }), exclude: touch ? ['pointer'] : [] }
		}),
		...(long ? [longTexts()] : [])
	],
	test: {
		name: `${webkit ? 'webkit' : 'storybook'}:${touch ? 'touch' : long ? 'long-texts' : theme}`,
		// Read by .storybook/preview.ts as the initial theme.
		env: { VITE_STORYBOOK_THEME: theme, ...(long && { VITE_STORYBOOK_LONG_TEXTS: 'true' }) },
		browser: {
			enabled: true,
			headless: true,
			provider: playwright({
				launchOptions: chromePath && !webkit ? { executablePath: chromePath } : {},
				contextOptions: {
					hasTouch: touch,
					isMobile: touch,
					// One of the runs is for players who asked their system for less motion (.storybook/motion.ts).
					reducedMotion: theme === 'high-contrast' ? 'reduce' : 'no-preference'
				}
			}),
			instances: [{ browser: webkit ? 'webkit' : 'chromium' }]
		}
	}
});

export default mergeConfig(
	viteConfig,
	defineConfig({
		test: {
			projects: [
				{
					extends: true,
					test: { name: 'unit', include: ['src/**/*.test.ts', '*.test.ts'], css: { include: [/app\.css/] } }
				},
				...storybookThemes.map((theme) => storybookProject({ theme })),
				storybookProject({ theme: 'light', touch: true }),
				// Verifies: NFR-I18N-04
				storybookProject({ theme: 'light', long: true }),
				...storybookThemes.map((theme) => storybookProject({ theme, webkit: true }))
			]
		}
	})
);
