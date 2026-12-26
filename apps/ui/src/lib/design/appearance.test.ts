import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const takeOverTextScale = vi.hoisted(() => vi.fn<() => Promise<number | null>>());
const setWindowTheme = vi.hoisted(() => vi.fn<(theme: 'light' | 'dark' | null) => Promise<null>>());
const setMode = vi.hoisted(() => vi.fn());
const stored = vi.hoisted(() => new Map<string, string>());
vi.mock('#lib/bindings.ts', async () => ({
	commands: {
		takeOverTextScale,
		setWindowTheme,
		...(await import('../../stories/mock-choices.ts')).mockChoices(stored)
	}
}));
vi.mock('mode-watcher', () => ({ setMode }));

// These tests run without a browser.
let page = new EventTarget();
const root = { style: { fontSize: '' }, dataset: {} as Record<string, string> };

beforeEach(() => {
	stored.clear();
	page = new EventTarget();
	takeOverTextScale.mockResolvedValue(null);
	setWindowTheme.mockResolvedValue(null);
	vi.stubGlobal('document', { documentElement: root });
	vi.stubGlobal('window', page);
});
afterEach(() => vi.unstubAllGlobals());

/** The app as it starts. */
async function start() {
	vi.resetModules();
	await (await import('#lib/choices.svelte.ts')).loadChoices();
	const { appearance } = await import('./appearance.svelte.ts');
	await appearance.start();
	return appearance;
}

// Verifies: FR-ACC-06, FR-APP-09
it.each([
	[null, '100%'],
	[1.25, '125%'],
	// The requirement's limits.
	[0.9, '100%'],
	[2.25, '200%']
])('starts from the text size of the system: %s', async (scale, size) => {
	takeOverTextScale.mockResolvedValue(scale);
	await start();
	expect(root.style.fontSize).toBe(size);
});

it('starts at the normal size if the system does not answer', async () => {
	takeOverTextScale.mockRejectedValue(new Error('refused'));
	await start();
	expect(root.style.fontSize).toBe('100%');
});

// Verifies: FR-ACC-06
it('follows a change in the settings of the system', async () => {
	await start();
	takeOverTextScale.mockResolvedValue(1.5);
	page.dispatchEvent(new Event('focus'));
	await vi.waitFor(() => expect(root.style.fontSize).toBe('150%'));
});

// Verifies: FR-APP-09
it('applies a change at once and keeps it for the next start', async () => {
	takeOverTextScale.mockResolvedValue(1.25);
	const before = await start();
	before.textSize = 150;
	before.density = 'compact';
	expect(root.style.fontSize).toBe('150%');
	expect(root.dataset.density).toBe('compact');

	root.style.fontSize = '';
	root.dataset = {};
	const after = await start();
	expect(after.textSize).toBe(150);
	expect(root.style.fontSize).toBe('150%');
	expect(root.dataset.density).toBe('compact');

	after.textSize = null;
	expect(root.style.fontSize).toBe('125%');
	expect((await start()).textSize).toBeNull();
});

// Verifies: FR-APP-09, FR-UI-09
it('follows the system until the player chooses a colour theme, and again after that', async () => {
	const before = await start();
	expect(before.theme).toBe('system');
	expect(setMode).toHaveBeenLastCalledWith('system');
	expect(setWindowTheme).toHaveBeenLastCalledWith(null);

	before.theme = 'dark';
	expect(setMode).toHaveBeenLastCalledWith('dark');
	expect(setWindowTheme).toHaveBeenLastCalledWith('dark');

	setMode.mockClear();
	const after = await start();
	expect(after.theme).toBe('dark');
	expect(setMode).toHaveBeenCalledExactlyOnceWith('dark');

	// Light or dark is left to the system.
	after.theme = 'contrast';
	expect(setMode).toHaveBeenLastCalledWith('system');
	expect(setWindowTheme).toHaveBeenLastCalledWith(null);
	after.theme = 'system';
	expect(setMode).toHaveBeenLastCalledWith('system');
	expect((await start()).theme).toBe('system');
});
