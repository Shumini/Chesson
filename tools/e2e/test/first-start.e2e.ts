// The first start of the real app: what it asks, that nothing has to be answered, and what the answers change.
import assert from 'node:assert/strict';
import { appTest, message } from '../src/app.ts';
import { until } from '../src/webdriver.ts';

// Verifies: FR-APP-02, FR-APP-03
appTest(
	'who skips everything is at Today after three screens, and is not asked again',
	async (app) => {
		await app.see(message('first_start_welcome'));
		assert.deepEqual(await app.session.find('//nav'), [], 'nothing else is there yet');
		await app.skipFirstStart();
		await app.see(message('today_add_games_button'));

		await app.restart();
		await app.see(message('screen_today'));
		await app.see(message('today_add_games_button'));
		assert.deepEqual(await app.session.find('//*[@data-slot="first-start"]'), []);
	},
	{ firstStart: true }
);

// Verifies: UF-01, FR-APP-02
appTest(
	'the answers set the first plan and the first puzzle rating, also where no site can be reached',
	async (app) => {
		const press = async (name: string) => (await app.get('button', message(name))).click();
		await press('first_start_continue');
		const name = await app.get('textbox', message('first_start_name_at', { site: 'Lichess' }));
		await name.type('anna');
		await until('the answer', async () => {
			const [answer] = await app.session.find(
				'//*[@role="status"][contains(., "tries again when you start")]'
			);
			return answer;
		});
		await press('first_start_continue');

		await app.see(message('first_start_goals'));
		const strength = message('first_start_strength_between', { from: '800', to: '1200' });
		await (await app.get('radio', strength)).click();
		await (await app.get('radio', '15 minutes')).click();
		await press('first_start_start');

		await app.see(message('screen_today'));
		// It would be 13 with 30 minutes.
		await app.see('Solve 6 puzzles');
		await app.see(message('today_reason_rating', { rating: '1000' }));
	},
	{ firstStart: true, puzzles: true, sites: ['lichess.org:443'] }
);
