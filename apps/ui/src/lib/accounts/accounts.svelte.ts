/** The player's accounts at Chess.com and Lichess, kept in Rust. */

import { Channel } from '@tauri-apps/api/core';
import { toast } from 'svelte-sonner';
import {
	commands,
	type AccountsDto_Serialize as Snapshot,
	type FiltersDto_Serialize as Filters,
	type SiteDto as Site
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import { gameList } from '#lib/library/games.svelte.ts';
import { gamesAdded } from '#lib/library/report.ts';
import { profile } from '#lib/profile/profile.svelte.ts';
import type { Account, SyncReport, Token } from './format.ts';

/** The window that is open. The details are those of the moment it was opened, whatever the account does next. */
export type AccountWindow =
	| { kind: 'add' }
	| { kind: 'edit'; account: Account }
	| { kind: 'token' }
	| { kind: 'details'; account: Account; report: SyncReport };

/** Whether a sync has ended since then. `before` is `undefined` for an account that is new since then. */
export function hasEnded(before: Account | undefined, now: Account): boolean {
	const isOver = now.sync.kind === 'done' || now.sync.kind === 'failed';
	return isOver && now.ended !== (before?.ended ?? null);
}

const imported = (account: Account | undefined): number =>
	account && 'report' in account.sync ? gamesAdded(account.sync.report.totals) : 0;

/** What the sync of an account did to the library since then: brought some games, or all that there will be. */
export function addedSince(before: Account | undefined, now: Account): 'some' | 'all' | 'none' {
	if (now.sync.kind === 'running') return imported(now) > imported(before) ? 'some' : 'none';
	if (hasEnded(before, now)) return imported(now) > 0 ? 'all' : 'none';
	// Paused, cancelled or offline, it may have stored more than it told.
	return before?.sync.kind === 'running' ? 'all' : 'none';
}

class Accounts {
	/** `null` until they are read. */
	all = $state.raw<Account[] | null>(null);
	/** How many hours lie between two syncs, or `null` when they run only on request. */
	syncEveryHours = $state<number | null>(null);
	/** The personal token for Lichess: whether there is one, and whether it works. */
	token = $state.raw<Token>({ kind: 'none' });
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
		try {
			this.#ask(await commands.addAccount(site, name, filters), undefined);
			this.#namesChanged();
			return null;
		} catch (e) {
			return messageOf(e);
		}
	};

	/** Changes an account, and returns why that failed, if it did. */
	change = async (account: Account, name: string, filters: Filters): Promise<string | null> => {
		try {
			const before = this.all?.find(({ id }) => id === account.id);
			if (await commands.changeAccount(account.id, name, filters)) {
				this.#ask(account.id, before);
				this.#namesChanged();
			}
			return null;
		} catch (e) {
			return messageOf(e);
		}
	};

	/** Keeps a personal token for Lichess, and returns why that failed, if it did. */
	setToken = async (token: string): Promise<string | null> => {
		try {
			await commands.setLichessToken(token);
			return null;
		} catch (e) {
			return messageOf(e);
		}
	};

	retryToken = () => this.#run(() => commands.retryLichessToken());

	removeToken = () => this.#run(() => commands.removeLichessToken());

	/** Gives up on a name or a token that is still being looked up. */
	cancelLookup = () => this.#run(() => commands.cancelLookup());

	/** Opens the details of an account's last sync. */
	showDetails = (account: Account) => {
		if ('report' in account.sync) this.window = { kind: 'details', account, report: account.sync.report };
	};

	remove = ({ id }: Account) =>
		this.#run(async () => {
			await commands.removeAccount(id);
			this.#namesChanged();
		});

	sync = (account: Account) =>
		this.#run(async () => {
			await commands.syncAccount(account.id);
			this.#ask(account.id, account);
		});

	/** From any screen, so it says why when it can't. */
	syncAll = async () => {
		for (const account of this.all ?? []) {
			await this.sync(account);
			if (this.error !== null) {
				toast.error(this.error);
				return;
			}
		}
	};

	setInterval = (hours: number | null) => this.#run(() => commands.setSyncInterval(hours));

	#ask(id: number, before: Account | undefined): void {
		this.#asked.set(id, before);
		// It may have ended by now.
		this.#tellEnded();
	}

	#show({ accounts, syncEveryHours, lichessToken }: Snapshot): void {
		const before = new Map(this.all?.map((account) => [account.id, account]));
		this.all = accounts;
		this.syncEveryHours = syncEveryHours;
		this.token = lichessToken;
		const added = new Set(accounts.map((account) => addedSince(before.get(account.id), account)));
		// The games of a removed account stay.
		const removed = [...before.values()].some(
			(account) => imported(account) > 0 && accounts.every(({ id }) => id !== account.id)
		);
		if (added.has('all') || removed) gameList.reload();
		else if (added.has('some')) gameList.grow();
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

	/** An account's name is one of the player's, and stays one when the account goes or gets another. */
	#namesChanged(): void {
		void profile.load();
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
