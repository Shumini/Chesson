/** The games list, read from the library one page at a time as it scrolls. */

import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import {
	commands,
	type GameCountsDto as GameCounts,
	type GameDto_Serialize as Game,
	type GamePageDto_Serialize as GamePage,
	type GameQueryDto_Serialize as GameQuery,
	type GameSortDto as GameSort
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { GameSelection } from './selection.svelte.ts';

export type { Game, GameSort };
export type Filters = Omit<GameQuery, 'offset' | 'limit'>;

const PAGE_SIZE = 100;
/** How often the list is read again while games keep coming or being reviewed. */
const GROWING_MS = 3000;

const UNFILTERED: Filters = {
	player: '',
	speed: null,
	pace: null,
	outcome: null,
	sort: 'date',
	ascending: false
};

/** Dates start at the newest and accuracy at the best, the rest at A or the fastest. */
const startsAscending = (sort: GameSort): boolean => sort !== 'date' && sort !== 'accuracy';

export class GameList {
	/** What is listed, and in which order. */
	filters = $state.raw(UNFILTERED);
	/** How many games match. `null` until the first answer. */
	total = $state<number | null>(null);
	/** How many games each choice of a filter leaves. `null` until the first answer. */
	counts = $state.raw<GameCounts | null>(null);
	/** Why the games could not be read. */
	error = $state<string | null>(null);

	/** The games that the player has chosen, to do something with all of them. */
	readonly selection = new GameSelection();

	/** How many games are above the first one in view. It outlasts the screen, like the filters. */
	top = 0;

	#read: (query: GameQuery) => Promise<GamePage>;
	#pages = new SvelteMap<number, Game[]>();
	/** The pages read since the last change. The others are shown until their turn comes. */
	#fresh = new Set<number>();
	/** The pages are of other filters or another order. */
	#outdated = false;
	/** Goes up when the pages read so far no longer hold. */
	#revision = $state(0);
	/** The first and last row in view. */
	#wanted: [number, number] = [0, 0];
	#reading = false;
	#growing: ReturnType<typeof setTimeout> | undefined;

	constructor(read: (query: GameQuery) => Promise<GamePage> = (query) => commands.listGames(query)) {
		this.#read = read;
	}

	/** Changes when the library may hold other games. */
	get revision(): number {
		return this.#revision;
	}

	/**
	 * Games were added or reviewed, and more are coming. The first ones of an empty library show at once, the rest every
	 * few seconds. A read that is running may end first: news comes faster than a slow read, which would never be shown.
	 */
	grow(): void {
		if (!this.#reading && (this.empty || this.total === null)) this.reload();
		else this.#growing ??= setTimeout(this.#reloadOnceRead, GROWING_MS);
	}

	#reloadOnceRead = (): void => {
		this.#growing = undefined;
		if (this.#reading) this.grow();
		else this.reload();
	};

	/** The library holds no games at all. */
	get empty(): boolean {
		return this.counts?.library === 0;
	}

	/** Some games may be left out. */
	get filtered(): boolean {
		const { player, speed, pace, outcome } = this.filters;
		return player.trim() !== '' || [speed, pace, outcome].some((filter) => filter !== null);
	}

	/** The game in this row, or `undefined` while it is being read. */
	row(index: number): Game | undefined {
		return this.#pages.get(Math.floor(index / PAGE_SIZE))?.[index % PAGE_SIZE];
	}

	/** Reads the games in these rows, if they are missing. */
	show(first: number, last: number): void {
		this.#wanted = [first, last];
		// Called from effects, which must not run again when a read ends.
		untrack(() => void this.#fill());
	}

	/** Lists from the top with other filters or another order. */
	change(filters: Partial<Filters>): void {
		this.filters = { ...this.filters, ...filters };
		const { sort: _, ascending: __, ...others } = filters;
		if (Object.keys(others).length > 0) this.selection.forgetAll();
		this.top = 0;
		this.#wanted = [0, 0];
		this.#outdated = true;
		this.reload();
	}

	/** Sorts by this, starting at the end that players look for first. */
	sortBy(sort: GameSort): void {
		this.change({ sort, ascending: startsAscending(sort) });
	}

	/** Lists every game, the newest first, such as after an import. */
	showNewest(): void {
		this.change(UNFILTERED);
	}

	clearFilters(): void {
		const { player, speed, pace, outcome } = UNFILTERED;
		this.change({ player, speed, pace, outcome });
	}

	/** Reads the games in view again, such as after an import. They stay on screen meanwhile. */
	reload(): void {
		clearTimeout(this.#growing);
		this.#growing = undefined;
		this.#revision += 1;
		this.#fresh.clear();
		void this.#fill();
	}

	/** One read at a time, always of the rows in view now, so fast scrolling and typing leave no queue behind. */
	async #fill(): Promise<void> {
		if (this.#reading) return;
		this.#reading = true;
		for (let page = this.#missing(); page !== null; page = this.#missing()) {
			const revision = this.#revision;
			try {
				const { total, games, counts } = await this.#read({
					...this.filters,
					offset: page * PAGE_SIZE,
					limit: PAGE_SIZE
				});
				if (revision !== this.#revision) continue;
				if (this.#outdated) this.#pages.clear();
				this.#outdated = false;
				this.#pages.set(page, games);
				this.#fresh.add(page);
				this.total = total;
				this.counts = counts;
				this.error = null;
			} catch (e) {
				if (revision !== this.#revision) continue;
				this.error = messageOf(e);
				break;
			}
		}
		this.#reading = false;
	}

	/** The first page in view that has to be read. */
	#missing(): number | null {
		const [first, last] = this.#wanted.map((row) => Math.floor(row / PAGE_SIZE)) as [number, number];
		if (this.total === null || this.#fresh.size === 0) return first;
		for (let page = first; page <= last && page * PAGE_SIZE < this.total; page += 1) {
			if (!this.#fresh.has(page)) return page;
		}
		return null;
	}
}

/** The newest games, for the screens that lead to them. */
export class LatestGames {
	/** `null` until they are read. */
	games = $state.raw<Game[] | null>(null);
	/** Why they could not be read. */
	error = $state<string | null>(null);

	#read: (query: GameQuery) => Promise<GamePage>;
	#reading: Promise<void> | null = null;
	/** The library may have changed since the running read began. */
	#outdated = false;

	constructor(read: (query: GameQuery) => Promise<GamePage> = (query) => commands.listGames(query)) {
		this.#read = read;
	}

	/** One read at a time, and once more if this is called meanwhile, so an import leaves no queue behind. */
	read = (): Promise<void> => {
		this.#outdated = true;
		return (this.#reading ??= this.#readAll().finally(() => (this.#reading = null)));
	};

	async #readAll(): Promise<void> {
		while (this.#outdated) {
			this.#outdated = false;
			try {
				this.games = (await this.#read({ ...UNFILTERED, offset: 0, limit: 3 })).games;
				this.error = null;
			} catch (e) {
				this.error = messageOf(e);
			}
		}
	}
}

export const latestGames = new LatestGames();

/** The list of the History screen. It keeps its filters while the player is on another screen. */
export const gameList = new GameList();
