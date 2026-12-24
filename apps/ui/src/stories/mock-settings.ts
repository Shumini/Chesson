/** Stands in for Rust behind Settings, with the settings of a player who has two accounts. */

import type { Channel } from '@tauri-apps/api/core';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { accounts } from '#lib/accounts/accounts.svelte.ts';
import { NO_FILTERS } from '#lib/accounts/format.ts';
import type {
	AccountDto_Serialize as Account,
	AccountsDto_Serialize as Accounts,
	BackgroundSettingsDto,
	DataFileDto,
	EngineSettingsDto_Serialize as EngineSettings,
	ProfileDto_Serialize as Profile
} from '#lib/bindings.ts';
import { network } from '#lib/network/network.svelte.ts';
import { LICENCES } from './licences.ts';

const account: Account = {
	id: 1,
	site: 'chesscom',
	name: 'Anna_L77',
	filters: NO_FILTERS,
	syncedAt: null,
	sync: { kind: 'none' },
	ended: null
};
const linked: Accounts = {
	accounts: [account, { ...account, id: 2, site: 'lichess', name: 'anna_l77' }],
	syncEveryHours: 6,
	lichessToken: { kind: 'none' }
};
const profile: Profile = { name: 'Anna Lindqvist', otherNames: ['Lindqvist-Berg, Anna'] };
const engine: EngineSettings = {
	threads: null,
	hashMb: null,
	automaticThreads: 4,
	automaticHashMb: 256,
	maxThreads: 8,
	hashSizesMb: [64, 256, 1024],
	timeLimitSeconds: null,
	timeLimitsSeconds: [10, 30, 60, 300, 900]
};
const background: BackgroundSettingsDto = {
	offline: false,
	notifications: true,
	automaticReviews: 20,
	hosts: [
		{ host: 'api.chess.com', site: 'chesscom', purpose: 'Fetches the games of the accounts you add.' },
		{ host: 'lichess.org', site: 'lichess', purpose: 'Fetches the games of the accounts you add.' }
	]
};
const file: DataFileDto = {
	path: '/Users/anna/Library/Application Support/app.chesson.desktop/library.sqlite',
	bytes: 48_300_000
};

export async function mockSettings(): Promise<() => void> {
	mockIPC((command, args) => {
		switch (command) {
			case 'profile':
				return profile;
			case 'engine_settings':
				return engine;
			case 'background_settings':
				return background;
			case 'data_file':
				return file;
			case 'app_info':
				return { version: '0.1.0', scoringVersion: 2 };
			case 'engine_name':
				return 'Stockfish 19';
			case 'licences':
				return LICENCES;
			case 'watch_accounts':
				(args as { events: Channel<Accounts> }).events.onmessage(linked);
				return null;
			default:
				return null;
		}
	});
	// The root layout does this when the app starts.
	await Promise.all([network.load(), accounts.watch(() => {})]);
	return clearMocks;
}
