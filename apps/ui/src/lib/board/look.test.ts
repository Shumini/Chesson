import { canMove, isDraggable, selectSquare, setSelected } from '@lichess-org/chessground/board';
import { configure } from '@lichess-org/chessground/config';
import { defaults } from '@lichess-org/chessground/state';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DEFAULT_LOOK, MOVE_METHODS, type BoardLook } from './look.svelte.ts';
import { inputOf } from './moves.ts';

const stored = vi.hoisted(() => new Map<string, string>());
vi.mock('#lib/bindings.ts', async () => ({
	commands: (await import('../../stories/mock-choices.ts')).mockChoices(stored)
}));

beforeEach(() => {
	stored.clear();
	// Chessground looks for touch support there.
	vi.stubGlobal('window', {});
});
afterEach(() => vi.unstubAllGlobals());

/** The app as it starts. */
async function start() {
	vi.resetModules();
	await (await import('#lib/choices.svelte.ts')).loadChoices();
	return (await import('./look.svelte.ts')).boardLook;
}

// Verifies: FR-APP-09, FR-UI-01, FR-UI-05
it('starts with Tournament and Chesson Regular, and keeps each change for the next start', async () => {
	const before = await start();
	expect(before.current).toEqual(DEFAULT_LOOK);
	const chosen: BoardLook = {
		theme: 'maple',
		pieceSet: 'cburnett',
		palette: 'pearl-graphite',
		coordinates: false,
		speed: 'slow',
		moveMethod: 'click'
	};
	for (const [key, value] of Object.entries(chosen)) before.change({ [key]: value });
	expect(before.current).toEqual(chosen);
	expect((await start()).current).toEqual(chosen);
});

it.each(['', '{', 'null', '[]', '{"theme":"diagram","speed":3,"moveMethod":null}'])(
	'ignores what it does not know: %s',
	async (saved) => {
		stored.set('board', saved);
		expect((await start()).current).toEqual(DEFAULT_LOOK);
	}
);

// Verifies: FR-APP-09, FR-APP-16
it.each(MOVE_METHODS)('moves pieces as the player chose: %s', (method) => {
	const board = () => {
		const state = defaults();
		configure(state, { movable: { free: false, dests: new Map([['e2', ['e4']]]) }, ...inputOf(method) });
		return state;
	};

	const clicked = board();
	selectSquare(clicked, 'e2');
	selectSquare(clicked, 'e4');
	expect(clicked.pieces.has('e4')).toBe(method !== 'drag');

	expect(isDraggable(board(), 'e2')).toBe(method !== 'click');

	// From the keyboard.
	const forced = board();
	setSelected(forced, 'e2');
	expect(canMove(forced, 'e2', 'e4')).toBe(true);
	selectSquare(forced, 'e4', true);
	expect(forced.pieces.has('e4')).toBe(true);
});
