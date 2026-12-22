/** The games list, read from the library one page at a time as it scrolls. */

import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import {
	commands,
	type GameDto_Serialize as Game,
	type GamePageDto_Serialize as GamePage,
	type GameQueryDto_Serialize as GameQuery,
	type GameSortDto as GameSort
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { Game, GameSort };
export type Filters = Omit<GameQuery, 'offset' | 'limit'>;

const PAGE_SIZE = 100;

const UNFILTERED: Filters = { player: '', speed: null, result: null, sort: 'date', ascending: false };

export class GameList {
	/** What is listed, and in which order. */
	filters = $state.raw(UNFILTERED);
	/** How many games match. `null` until the first answer. */
	total = $state<number | null>(null);
	/** The library holds no games at all. */
	empty = $state(false);
	/** Why the games could not be read. */
	error = $state<string | null>(null);

	#read: (query: GameQuery) => Promise<GamePage>;
	#pages = new SvelteMap<number, Game[]>();
	/** The pages read since the last change. The others are shown until their turn comes. */
	#fresh = new Set<number>();
	/** The pages are of other filters or another order. */
	#outdated = false;
	/** Goes up when the pages read so far no longer hold. */
	#revision = 0;
	/** The first and last row in view. */
	#wanted: [number, number] = [0, 0];
	#reading = false;

	constructor(read: (query: GameQuery) => Promise<GamePage> = (query) => commands.listGames(query)) {
		this.#read = read;
	}

	get #filtered(): boolean {
		return this.filters.player.trim() !== '' || this.filters.speed !== null || this.filters.result !== null;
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
		this.#wanted = [0, 0];
		this.#outdated = true;
		this.reload();
	}

	/** Lists in the order of this column, or turns the order round if it is that already. */
	sortBy(sort: GameSort): void {
		const { sort: before, ascending } = this.filters;
		// Dates start at the newest, the rest at A or the fastest.
		this.change({ sort, ascending: sort === before ? !ascending : sort !== 'date' });
	}

	clearFilters(): void {
		const { player, speed, result } = UNFILTERED;
		this.change({ player, speed, result });
	}

	/** Reads the games in view again, such as after an import. They stay on screen meanwhile. */
	reload(): void {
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
				const { total, games } = await this.#read({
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
				this.empty = total === 0 && !this.#filtered;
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

/** The list of the Review screen. It keeps its filters while the player is on another screen. */
export const gameList = new GameList();
