import { beforeEach, expect, it, vi } from 'vitest';
import type { Game } from '#lib/library/games.svelte.ts';
import { openGame } from './actions.ts';
import type { Analyze, Answer } from './analyze.svelte.ts';

vi.mock('svelte-sonner', () => ({ toast: Object.assign(vi.fn(), { error: vi.fn(), dismiss: vi.fn() }) }));

const game = (mySide: Game['mySide']) => ({ id: 7, mySide }) as Game;
const change = vi.fn<Analyze['change']>();
const analyze = { change, isBlank: true, orientation: 'w' } as unknown as Analyze;

beforeEach(() => {
	change.mockReset();
	change.mockResolvedValue({ kind: 'changed', hasCutLines: false } as Answer);
	analyze.orientation = 'w';
});

it('shows a game from the side of the player', async () => {
	await openGame(analyze, game('black'));
	expect(change).toHaveBeenCalledWith({ kind: 'open', game: 7 });
	expect(analyze.orientation).toBe('b');
	await openGame(analyze, game('white'));
	expect(analyze.orientation).toBe('w');
	await openGame(analyze, game('black'));
	await openGame(analyze, game(null));
	expect(analyze.orientation).toBe('w');
});

it('leaves the board alone when the game can’t be opened', async () => {
	change.mockRejectedValue(new Error('This game is no longer in the library.'));
	const show = vi.fn();
	await openGame(analyze, game('black'), show);
	expect(show).not.toHaveBeenCalled();
	expect(analyze.orientation).toBe('w');
});

it('opens a game once for a double click, however long the way to it takes', async () => {
	let arrive = () => {};
	const show = vi.fn(() => new Promise<void>((resolve) => (arrive = resolve)));
	const first = openGame(analyze, game('white'), show);
	await vi.waitFor(() => expect(show).toHaveBeenCalled());
	await openGame(analyze, game('white'), show);
	expect(change).toHaveBeenCalledOnce();
	arrive();
	await first;
	await openGame(analyze, game('white'));
	expect(change).toHaveBeenCalledTimes(2);
});
