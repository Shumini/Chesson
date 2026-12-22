/** The player's accounts at Chess.com and Lichess, kept in Rust. */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type AccountsDto_Serialize as Snapshot,
	type FiltersDto_Serialize as Filters,
	type SiteDto as Site
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList } from '#lib/library/games.svelte.ts';
import { myNames } from '#lib/library/names.svelte.ts';
import type { Account } from './format.ts';

/** The window that is open. */
export type AccountWindow =
	{ kind: 'add' } | { kind: 'edit'; account: Account } | { kind: 'details'; id: number };

/** Whether a sync has ended since then. `before` is `undefined` for an account that is new since then. */
export function hasEnded(before: Account | undefined, now: Account): boolean {
	if (now.sync.kind !== 'done' && now.sync.kind !== 'failed') return false;
	return before?.sync.kind !== now.sync.kind || before.syncedAt !== now.syncedAt;
}

const imported = ({ sync }: Account): number =>
	'report' in sync ? sync.report.totals.stored + sync.report.totals.continued : 0;

class Accounts {
	/** `null` until they are read. */
	all = $state.raw<Account[] | null>(null);
	/** How many hours lie between two syncs, or `null` when they run only on request. */
	syncEveryHours = $state<number | null>(null);
	/** Why the accounts could not be read or changed. */
	error = $state<string | null>(null);
	window = $state.raw<AccountWindow | null>(null);

	/** The accounts that the player asked to sync, as they were then. */
	#asked = new Map<number, Account | undefined>();
	#onEnded: (account: Account) => void = () => {};

	/** Starts listening. `onEnded` is called when a sync ends that the player asked for. */
	watch(onEnded: (account: Account) => void): Promise<void> {
		this.#onEnded = onEnded;
		return this.#run(() => commands.watchAccounts(new Channel<Snapshot>((snapshot) => this.#show(snapshot))));
	}

	/** Adds an account, and returns why that failed, if it did. */
	add = async (site: Site, name: string, filters: Filters): Promise<string | null> => {
		const before = this.all ?? [];
		try {
			const id = await commands.addAccount(site, name, filters);
			this.#ask(
				id,
				before.find((account) => account.id === id)
			);
			this.#namesChanged();
			return null;
		} catch (e) {
			return messageOf(e);
		}
	};

	/** Changes an account, and returns why that failed, if it did. */
	change = async (account: Account, name: string, filters: Filters): Promise<string | null> => {
		try {
			await commands.changeAccount(account.id, name, filters);
			this.#ask(account.id, account);
			this.#namesChanged();
			return null;
		} catch (e) {
			return messageOf(e);
		}
	};

	remove = ({ id }: Account) => this.#run(() => commands.removeAccount(id));

	sync = (account: Account) =>
		this.#run(async () => {
			this.#ask(account.id, account);
			await commands.syncAccount(account.id);
		});

	syncAll = () => {
		for (const account of this.all ?? []) void this.sync(account);
	};

	setInterval = (hours: number | null) => this.#run(() => commands.setSyncInterval(hours));

	#ask(id: number, before: Account | undefined): void {
		this.#asked.set(id, before);
		// It may have ended by now.
		this.#tellEnded();
	}

	#show({ accounts, syncEveryHours }: Snapshot): void {
		const before = new Map(this.all?.map((account) => [account.id, account]));
		this.all = accounts;
		this.syncEveryHours = syncEveryHours;
		// New games show up when a sync ends, and the first ones of an empty library at once.
		const added = accounts.some(
			(account) =>
				imported(account) > 0 &&
				(gameList.empty || (account.sync.kind !== 'running' && hasEnded(before.get(account.id), account)))
		);
		if (added) gameList.reload();
		this.#tellEnded();
	}

	#tellEnded(): void {
		for (const [id, before] of this.#asked) {
			const account = this.all?.find((account) => account.id === id);
			if (account && hasEnded(before, account)) {
				this.#asked.delete(id);
				this.#onEnded(account);
			}
		}
	}

	/** An account's name is one of the player's. */
	#namesChanged(): void {
		void myNames.load();
		gameList.reload();
	}

	async #run(command: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await command();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const accounts = new Accounts();
