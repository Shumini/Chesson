import { defineMain } from '@storybook/sveltekit/node';

export default defineMain({
	framework: '@storybook/sveltekit',
	stories: ['../src/**/*.stories.svelte'],
	addons: ['@storybook/addon-a11y', '@storybook/addon-vitest'],
	// Local-first: Storybook sends no usage data and does not check for updates.
	core: { disableTelemetry: true, disableWhatsNewNotifications: true }
});
