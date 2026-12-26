// What the real app asks the internet for. Every other test checks too that it asks for nothing by itself.
import assert from 'node:assert/strict';
import { appTest, message } from '../src/app.ts';
import { importGames } from '../src/games.ts';
import { until } from '../src/webdriver.ts';

// Verifies: FR-DAT-08, NFR-PRIV-01, NFR-REL-05
appTest(
	'with Stay offline, nothing is sent from any screen, also after a restart',
	async (app) => {
		const press = async (role: 'button' | 'link', name: string) =>
			(await app.get(role, message(name))).click();

		// Online, looking up a name asks Lichess. So this test would notice it.
		await press('button', 'first_start_continue');
		const name = await app.get('textbox', message('first_start_name_at', { site: 'Lichess' }));
		await name.type('anna');
		await until('the question to Lichess', () => Promise.resolve(app.asked.includes('lichess.org:443')));
		await press('button', 'first_start_continue');
		await press('button', 'first_start_start');
		await app.see(message('screen_today'));

		await press('link', 'screen_settings');
		await press('link', 'settings_network');
		await (await app.get('switch', message('network_offline'))).click();
		await app.see(message('shell_offline'));
		await app.restart();
		await app.see(message('shell_offline'));
		app.asked.length = 0;

		// What works on this computer goes on working.
		await press('link', 'screen_today');
		await importGames(
			app,
			'[White "Ann"] [Black "Ben"] [Result "0-1"] 1. f3 e5 2. g4 Qh4# 0-1',
			'Import 1 game'
		);
		await app.openBoard();
		await app.typeMove('e4');
		await app.moves('1. e4');
		await press('link', 'screen_review');
		await press('link', 'screen_train');
		await app.see(message('common_waiting_for_network'));

		// What needs a site says so, or waits.
		await press('link', 'screen_settings');
		for (const section of ['settings_profile', 'data_title', 'about_title']) await press('link', section);

		await app.restart();
		await app.see(message('shell_offline'));
		assert.deepEqual(app.asked, []);
	},
	{ firstStart: true, sites: ['lichess.org:443'] }
);
