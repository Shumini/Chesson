import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** The module as a new start of the app loads it. */
async function start() {
	vi.resetModules();
	await (await import('#lib/choices.svelte.ts')).loadChoices();
	return (await import('./remembered.svelte.ts')).remembered;
}

const stored = vi.hoisted(() => new Map<string, string>());
vi.mock('#lib/bindings.ts', async () => ({
	commands: (await import('../../stories/mock-choices.ts')).mockChoices(stored)
}));
beforeEach(() => {
	stored.clear();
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

it.each(['', '"wide"', '-5', '0', 'null', '1e999'])('ignores a stored width of "%s"', async (width) => {
	stored.set('panelWidth', width);
	expect((await start()).panel).toBeNull();
});

// Verifies: FR-APP-11
it('remembers how the engine is shown', async () => {
	expect((await start()).engine).toEqual({ on: true, lines: 3, arrows: true });
	(await start()).engine = { on: false, lines: 5, arrows: false };
	expect((await start()).engine).toEqual({ on: false, lines: 5, arrows: false });
});

it.each(['', 'null', '[1]', '{"lines":9,"on":"no"}'])('ignores what is wrong in "%s"', async (engine) => {
	stored.set('engineView', engine);
	expect((await start()).engine).toEqual({ on: true, lines: 3, arrows: true });
});
