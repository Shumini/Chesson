import adapter from '@sveltejs/adapter-static';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';

// Tauri serves the UI as a static single-page app; there is no server.
// Test projects (unit and Storybook) live in vitest.config.ts.
export default defineConfig({
	plugins: [
		// Writes the functions for the texts in messages/. `prepare` and `check` in package.json do the same.
		paraglideVitePlugin({
			project: './project.inlang',
			outdir: './src/lib/paraglide',
			strategy: ['baseLocale']
		}),
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) => (filename.split(/[/\\]/).includes('node_modules') ? undefined : true)
			},
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	clearScreen: false,
	server: { port: 5173, strictPort: true }
});
