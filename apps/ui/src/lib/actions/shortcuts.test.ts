import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const stored = new Map<string, string>();

beforeEach(() => {
	stored.clear();
	vi.stubGlobal('localStorage', {
		getItem: (key: string) => stored.get(key) ?? null,
		setItem: (key: string, value: string) => stored.set(key, value)
	});
});
afterEach(() => vi.unstubAllGlobals());

/** The app as it starts. */
async function start() {
	vi.resetModules();
	const [{ shortcuts }, { ActionRegistry }] = await Promise.all([
		import('./shortcuts.svelte.ts'),
		import('./registry.svelte.ts')
	]);
	return { shortcuts, registry: new ActionRegistry() };
}

// Verifies: FR-APP-05
it('keeps a changed shortcut for the next start, where it works instead of the first one', async () => {
	expect((await start()).shortcuts.change('import-games', 'Mod+I')).toBeNull();

	const { shortcuts, registry } = await start();
	expect(shortcuts.of('import-games')).toBe('Mod+I');
	const run = vi.fn();
	registry.add({ 'import-games': { run } });
	const press = (key: string) => {
		const event = { key, code: '', ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
		registry.onKeydown({ ...event, preventDefault: vi.fn(), target: null } as unknown as KeyboardEvent);
	};
	vi.stubGlobal('Element', class {});
	press('o');
	expect(run).not.toHaveBeenCalled();
	press('i');
	expect(run).toHaveBeenCalledOnce();
});

// Verifies: FR-APP-05
it('refuses a shortcut that another action has, and names that action', async () => {
	const { shortcuts } = await start();
	expect(shortcuts.change('import-games', 'Mod+K')).toBe('show-commands');
	expect(shortcuts.of('import-games')).toBe('Mod+O');
	// Its own is no conflict.
	expect(shortcuts.change('import-games', 'Mod+O')).toBeNull();
	expect(shortcuts.areChanged).toBe(false);

	shortcuts.change('show-commands', 'Mod+J');
	expect(shortcuts.change('import-games', 'Mod+K')).toBeNull();
	expect(shortcuts.reset('show-commands')).toBe('import-games');
	expect(shortcuts.of('show-commands')).toBe('Mod+J');
});

// Verifies: FR-APP-05
it('puts the first shortcuts back, one by one or all of them', async () => {
	const { shortcuts } = await start();
	// An action without a shortcut can get one, and lose it again.
	shortcuts.change('add-account', 'Mod+Shift+A');
	shortcuts.change('flip-board', 'B');
	expect(shortcuts.reset('add-account')).toBeNull();
	expect(shortcuts.of('add-account')).toBeUndefined();
	expect(shortcuts.of('flip-board')).toBe('B');
	shortcuts.resetAll();
	expect(shortcuts.of('flip-board')).toBe('F');
	expect((await start()).shortcuts.areChanged).toBe(false);
});

it('leaves a shortcut to the player when a later version gives it to another action', async () => {
	// As if Mod+S had been free when the player chose it.
	stored.set('chesson.shortcuts', '{"import-games":"Mod+S"}');
	const { shortcuts } = await start();
	expect(shortcuts.of('import-games')).toBe('Mod+S');
	expect(shortcuts.of('save-analysis')).toBeUndefined();
});

it.each(['{', 'null', '[1]', '{"gone":"Mod+J","flip-board":"Enter","import-games":5}'])(
	'ignores what it does not know: %s',
	async (saved) => {
		stored.set('chesson.shortcuts', saved);
		expect((await start()).shortcuts.areChanged).toBe(false);
	}
);

it('gives a shortcut that was saved twice to one action only', async () => {
	stored.set('chesson.shortcuts', '{"import-games":"Mod+J","flip-board":"Mod+J"}');
	const { shortcuts } = await start();
	expect([shortcuts.of('import-games'), shortcuts.of('flip-board')]).toEqual(['Mod+J', 'F']);
});

// Verifies: FR-APP-05
it('groups every action once, and those that need the board apart', async () => {
	const { shortcuts } = await start();
	const { actionIds } = await import('./catalogue.ts');
	const groupOf = (id: string) => shortcuts.groups.find(({ actions }) => actions.some((it) => it === id))?.id;
	expect(shortcuts.groups.flatMap(({ actions }) => actions).toSorted()).toEqual(actionIds.toSorted());
	expect(groupOf('flip-board')).toBe('onBoard');
	expect(groupOf('copy-pgn')).toBe('board');

	shortcuts.change('flip-board', 'Mod+B');
	shortcuts.change('import-games', 'I');
	expect(groupOf('flip-board')).toBe('board');
	expect(groupOf('import-games')).toBe('onBoard');
});
