import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
	GameDto_Serialize as Game,
	GamePageDto_Serialize as GamePage,
	GameQueryDto_Serialize as GameQuery
} from '#lib/bindings.ts';
import { GameList, LatestGames } from './games.svelte.ts';

const game = (id: number) => ({ id }) as Game;

/** What a read answers, from a library of this many games. */
const page = (total: number, games: Game[], library = total): GamePage => ({
	total,
	games,
	counts: {
		library,
		anyMine: true,
		outcomes: { all: total, won: 0, drawn: 0, lost: 0 },
		times: { all: total, speeds: [] }
	}
});

/** A library of `total` games whose id is their row. */
function library(total: number) {
	return vi.fn(async ({ offset, limit }: GameQuery) => {
		const length = Math.max(0, Math.min(limit, total - offset));
		return page(
			total,
			Array.from({ length }, (_, i) => game(offset + i))
		);
	});
}

// Verifies: FR-DB-01
describe('GameList', () => {
	it('reads only the pages in view, once', async () => {
		const read = library(50_000);
		const list = new GameList(read);
		list.show(0, 20);
		await vi.waitFor(() => expect(list.row(20)?.id).toBe(20));
		expect(list.total).toBe(50_000);
		list.show(39_990, 40_010);
		await vi.waitFor(() => expect(list.row(40_010)?.id).toBe(40_010));
		list.show(0, 20);
		await Promise.resolve();
		expect(read.mock.calls.map(([query]) => query.offset)).toEqual([0, 39_900, 40_000]);
		expect(list.row(200)).toBeUndefined();
	});

	it('skips the rows that fast scrolling passed', async () => {
		const read = library(50_000);
		const list = new GameList(read);
		for (let row = 0; row < 40_000; row += 1000) list.show(row, row + 20);
		await vi.waitFor(() => expect(list.row(39_000)).toBeDefined());
		expect(read.mock.calls.length).toBeLessThanOrEqual(2);
	});

	it('drops the answer to filters that changed meanwhile', async () => {
		const read = vi.fn(async ({ player }: GameQuery) =>
			player === 'anna' ? page(1, [game(7)], 2) : page(2, [game(1), game(2)])
		);
		const list = new GameList(read);
		list.show(0, 20);
		list.change({ player: 'an' });
		list.change({ player: 'anna' });
		await vi.waitFor(() => expect(list.row(0)?.id).toBe(7));
		expect(list.total).toBe(1);
		expect(list.row(1)).toBeUndefined();
		expect(read).toHaveBeenCalledTimes(2);
	});

	it('keeps the games on screen while it reads them again', async () => {
		const read = library(300);
		const list = new GameList(read);
		list.show(95, 105);
		await vi.waitFor(() => expect(list.row(105)).toBeDefined());
		const missing: number[] = [];
		read.mockImplementation(async ({ offset }: GameQuery) => {
			if (!list.row(95) || !list.row(105)) missing.push(offset);
			return page(
				299,
				Array.from({ length: 100 }, (_, i) => game(offset + i + 1))
			);
		});
		list.reload();
		await vi.waitFor(() => expect(list.row(105)?.id).toBe(106));
		expect(list.row(95)?.id).toBe(96);
		expect(missing).toEqual([]);
	});

	it('tells whether filters may leave games out, and lifts them without touching the order', async () => {
		const read = library(9);
		const list = new GameList(read);
		expect(list.filtered).toBe(false);
		list.sortBy('result');
		list.change({ outcome: 'lost' });
		expect(list.filtered).toBe(true);
		list.change({ outcome: null, speed: 'blitz', pace: '180+2' });
		expect(list.filtered).toBe(true);
		list.clearFilters();
		expect(list.filtered).toBe(false);
		expect(list.filters).toMatchObject({
			outcome: null,
			speed: null,
			pace: null,
			sort: 'result',
			ascending: true
		});
		await vi.waitFor(() => expect(list.counts?.library).toBe(9));
	});

	it('is empty only when there is nothing to filter', async () => {
		const read = vi.fn(async ({ player }: GameQuery) =>
			player === '' ? page(1, [game(1)]) : page(0, [], 1)
		);
		const list = new GameList(read);
		list.change({ player: 'nobody' });
		await vi.waitFor(() => expect(list.total).toBe(0));
		expect(list.empty).toBe(false);
		// The answer to the old filters says nothing about the library.
		list.clearFilters();
		expect(list.empty).toBe(false);
	});

	it('starts each order at the end that players look for first', () => {
		const list = new GameList(library(1));
		list.sortBy('white');
		expect(list.filters).toMatchObject({ sort: 'white', ascending: true });
		list.sortBy('date');
		expect(list.filters).toMatchObject({ sort: 'date', ascending: false });
	});

	it('says why the games could not be read, and reads again', async () => {
		const read = library(3);
		read.mockRejectedValueOnce({ kind: 'library', message: 'The library is damaged.' });
		const list = new GameList(read);
		list.show(0, 20);
		await vi.waitFor(() => expect(list.error).toBe('The library is damaged.'));
		list.reload();
		await vi.waitFor(() => expect(list.total).toBe(3));
		expect(list.error).toBeNull();
	});
});

it('shows the newest games after an import, whatever was looked for before', async () => {
	const read = library(500);
	const list = new GameList(read);
	list.change({ player: 'nobody', sort: 'white', ascending: true });
	list.top = 40;
	list.showNewest();
	expect(list.filters).toEqual({
		player: '',
		speed: null,
		pace: null,
		outcome: null,
		sort: 'date',
		ascending: false
	});
	expect(list.top).toBe(0);
	await vi.waitFor(() => expect(list.total).toBe(500));
});

// Verifies: UF-02
describe('while an import runs', () => {
	beforeEach(() => void vi.useFakeTimers());
	afterEach(() => void vi.useRealTimers());

	it('shows the first games at once, and more of them every few seconds', async () => {
		let total = 0;
		const read = vi.fn(async (query: GameQuery) => library(total)(query));
		const list = new GameList(read);
		list.show(0, 0);
		await vi.advanceTimersByTimeAsync(0);
		expect(list.empty).toBe(true);

		total = 10;
		list.grow();
		await vi.advanceTimersByTimeAsync(0);
		expect(list.total).toBe(10);

		// Rust tells of new games several times a second.
		for (total = 20; total < 1020; total += 20) {
			list.grow();
			await vi.advanceTimersByTimeAsync(100);
		}
		expect(list.total).toBeGreaterThan(300);
		expect(read.mock.calls.length).toBeLessThanOrEqual(4);

		// At the end it is read at once, and not again after that.
		list.reload();
		await vi.advanceTimersByTimeAsync(0);
		expect(list.total).toBe(1020);
		const calls = read.mock.calls.length;
		await vi.advanceTimersByTimeAsync(10_000);
		expect(read).toHaveBeenCalledTimes(calls);
	});

	it.each([400, 5000])('lets a read of %i ms end before it starts the next', async (duration) => {
		let total = 0;
		const read = vi.fn(async (query: GameQuery) => {
			const answer = await library(total)(query);
			await new Promise((resolve) => setTimeout(resolve, duration));
			return answer;
		});
		const list = new GameList(read);
		for (total = 20; total < 4020; total += 20) {
			list.grow();
			await vi.advanceTimersByTimeAsync(100);
			if (total === duration / 5 + 20) expect(list.total).toBe(20);
		}
		expect(list.total).toBeGreaterThan(1000);
		// The other pages read their own part again each time this goes up.
		expect(list.revision).toBeLessThanOrEqual(7);
	});
});

describe('LatestGames', () => {
	it('reads the three newest games, whatever the list is filtered by', async () => {
		const read = library(50);
		const latest = new LatestGames(read);
		await latest.read();
		expect(latest.games?.map(({ id }) => id)).toEqual([0, 1, 2]);
		expect(read).toHaveBeenCalledWith(
			expect.objectContaining({
				player: '',
				speed: null,
				pace: null,
				outcome: null,
				sort: 'date',
				ascending: false
			})
		);
	});

	it('reads one at a time, and once more for whatever changed meanwhile', async () => {
		const answers: ((page: GamePage) => void)[] = [];
		const read = vi.fn(() => new Promise<GamePage>((resolve) => answers.push(resolve)));
		const latest = new LatestGames(read);
		const first = latest.read();
		void latest.read();
		void latest.read();
		expect(read).toHaveBeenCalledTimes(1);
		answers[0]?.(page(1, [game(1)]));
		await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(2));
		expect(latest.games?.map(({ id }) => id)).toEqual([1]);
		answers[1]?.(page(2, [game(2), game(1)]));
		await first;
		expect(latest.games?.map(({ id }) => id)).toEqual([2, 1]);
		expect(read).toHaveBeenCalledTimes(2);
	});

	it('knows an empty library from one that can’t be read', async () => {
		const empty = new LatestGames(library(0));
		await empty.read();
		expect(empty.games).toEqual([]);
		const broken = new LatestGames(() => Promise.reject(new Error('The library file is damaged.')));
		await broken.read();
		expect(broken.games).toBeNull();
		expect(broken.error).toBe('The library file is damaged.');
	});
});
