import { beforeEach, expect, it, vi } from 'vitest';
import { toast } from 'svelte-sonner';
import { commands } from '#lib/bindings.ts';
import { deleteGame } from './actions.ts';
import type { Game } from './games.svelte.ts';

vi.mock('svelte-sonner', () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }));
vi.mock('./games.svelte.ts', () => ({ gameList: { reload: vi.fn() } }));
vi.mock('#lib/bindings.ts', () => ({ commands: { deleteGame: vi.fn(), restoreGame: vi.fn() } }));

const game = (id: string) => ({ id, white: `White ${id}`, black: `Black ${id}` }) as unknown as Game;

/** The last message, as it was shown. */
function message() {
	const [title, options] = vi.mocked(toast).mock.lastCall!;
	const action = options!.action as { label: string; onClick: () => void };
	return { title, ...options!, action, close: options!.onAutoClose as () => void };
}

beforeEach(() => vi.clearAllMocks());

// Verifies: FR-APP-14
it('offers for 10 seconds to undo every deletion on screen', async () => {
	await deleteGame(game('1'));
	expect(message()).toMatchObject({
		title: 'Game deleted',
		description: 'White 1 – Black 1',
		duration: 10_000,
		action: { label: 'Undo' }
	});
	await deleteGame(game('2'));
	await deleteGame(game('3'));
	expect(message()).toMatchObject({
		title: '3 games deleted',
		description: 'White 3 – Black 3 and 2 more',
		action: { label: 'Undo all' }
	});
	message().action.onClick();
	expect(vi.mocked(commands.restoreGame).mock.calls.flat().sort()).toEqual(['1', '2', '3']);

	await deleteGame(game('4'));
	expect(message().title).toBe('Game deleted');
	message().close();
	await deleteGame(game('5'));
	expect(message().title).toBe('Game deleted');
	message().close();
});

it('says so when a game could not be deleted', async () => {
	vi.mocked(commands.deleteGame).mockRejectedValueOnce({ kind: 'store', message: 'The disk is full.' });
	await deleteGame(game('1'));
	expect(toast.error).toHaveBeenCalledWith('The disk is full.');
	expect(toast).not.toHaveBeenCalled();
});
