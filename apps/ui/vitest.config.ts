import { fileURLToPath } from 'node:url';
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin';
import { playwright } from '@vitest/browser-playwright';
import { defineConfig, mergeConfig, type TestProjectInlineConfiguration } from 'vitest/config';
import viteConfig from './vite.config.ts';

// Stories run once per theme so that axe checks colour contrast in each of them.
const storybookThemes = ['light', 'dark', 'high-contrast', 'high-contrast-dark'];

// CI installs Playwright's Chromium; locally, CHROME_PATH can point at an installed Chrome instead.
const chromePath = process.env.CHROME_PATH;

const storybookProject = (theme: string): TestProjectInlineConfiguration => ({
	extends: true,
	plugins: [storybookTest({ configDir: fileURLToPath(new URL('.storybook', import.meta.url)) })],
	test: {
		name: `storybook:${theme}`,
		// Read by .storybook/preview.ts as the initial theme.
		env: { VITE_STORYBOOK_THEME: theme },
		browser: {
			enabled: true,
			headless: true,
			provider: playwright({ launchOptions: chromePath ? { executablePath: chromePath } : {} }),
			// WebKit as well (macOS, iOS and Linux render with it): https://github.com/Shumini/Chesson/issues/31
			instances: [{ browser: 'chromium' }]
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
					test: { name: 'unit', include: ['src/**/*.test.ts'], css: { include: [/app\.css/] } }
				},
				...storybookThemes.map(storybookProject)
			]
		}
	})
);
