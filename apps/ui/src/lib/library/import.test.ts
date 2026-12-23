import { beforeEach, describe, expect, it, vi } from 'vitest';
import { commands } from '#lib/bindings.ts';
import { imports } from './import.svelte.ts';

vi.mock('#lib/bindings.ts', () => ({ commands: { markMyName: vi.fn(), whichAreMine: vi.fn() } }));
vi.mock('./games.svelte.ts', () => ({ gameList: { reload: vi.fn() } }));

const names = ['Anna Lindqvist', 'Bob'];

// Verifies: FR-IMP-10
describe('marking a player in the offer', () => {
	beforeEach(() => {
		imports.state = {
			kind: 'ready',
			offer: {
				names: [],
				fileCount: 0,
				games: 9,
				regulars: names.map((name) => ({ name, games: 9 })),
				unreadable: []
			}
		};
	});

	it('shows who is the player now', async () => {
		vi.mocked(commands.whichAreMine).mockResolvedValue(['Bob']);
		await imports.mark('Bob', true);
		expect(commands.markMyName).toHaveBeenLastCalledWith('Bob', true);
		expect(commands.whichAreMine).toHaveBeenLastCalledWith(names);
		expect(imports.mine).toEqual(['Bob']);
		expect(imports.error).toBeNull();
	});

	it('says why a name of the profile stays the player’s', async () => {
		vi.mocked(commands.whichAreMine).mockResolvedValue(['Anna Lindqvist']);
		await imports.mark('Anna Lindqvist', false);
		expect(imports.error).toBe('“Anna Lindqvist” is in your profile. You can change that in Settings.');
		await imports.mark('Bob', false);
		expect(imports.error).toBeNull();
	});

	it('takes quick changes one after another', async () => {
		const mine = new Set(['Bob']);
		vi.mocked(commands.markMyName).mockImplementation(async (name, isMine) => {
			if (isMine) mine.add(name);
			else mine.delete(name);
			return null;
		});
		vi.mocked(commands.whichAreMine).mockImplementation(async () => [...mine]);
		const seen: (string | null)[] = [];
		await Promise.all([
			imports.mark('Bob', false).then(() => seen.push(imports.error)),
			imports.mark('Bob', true).then(() => seen.push(imports.error))
		]);
		expect(seen).toEqual([null, null]);
		expect(imports.mine).toEqual(['Bob']);
	});
});
