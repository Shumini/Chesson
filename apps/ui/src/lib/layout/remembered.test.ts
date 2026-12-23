import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** The module as a new start of the app loads it. */
async function start() {
	vi.resetModules();
	return (await import('./remembered.svelte.ts')).remembered;
}

// These tests run without a browser.
const stored = new Map<string, string>();
beforeEach(() => {
	stored.clear();
	vi.stubGlobal('localStorage', {
		getItem: (key: string) => stored.get(key) ?? null,
		setItem: (key: string, value: string) => stored.set(key, value),
		removeItem: (key: string) => stored.delete(key)
	});
});
afterEach(() => vi.unstubAllGlobals());

// Verifies: FR-APP-11
it('remembers the panel and the screen for the next start', async () => {
	const before = await start();
	expect(before.panel).toBeNull();
	expect(before.screen).toBeNull();
	before.panel = 473;
	before.screen = '/analyze';

	const after = await start();
	expect(after.panel).toBe(473);
	expect(after.screen).toBe('/analyze');

	after.panel = null;
	expect((await start()).panel).toBeNull();
});

// Verifies: FR-APP-11
it('remembers the section of Settings', async () => {
	expect((await start()).settingsSection).toBeNull();
	(await start()).settingsSection = 'sounds';
	expect((await start()).settingsSection).toBe('sounds');
});

it.each(['', 'wide', '-5', '0', 'Infinity'])('ignores a stored width of "%s"', async (width) => {
	stored.set('chesson.panel-width', width);
	expect((await start()).panel).toBeNull();
});

// Verifies: FR-APP-11
it('remembers how the engine is shown', async () => {
	expect((await start()).engine).toEqual({ on: true, lines: 3, arrows: true });
	(await start()).engine = { on: false, lines: 5, arrows: false };
	expect((await start()).engine).toEqual({ on: false, lines: 5, arrows: false });
});

it.each(['', 'null', '[1]', '{"lines":9,"on":"no"}'])('ignores what is wrong in "%s"', async (engine) => {
	stored.set('chesson.engine', engine);
	expect((await start()).engine).toEqual({ on: true, lines: 3, arrows: true });
});
