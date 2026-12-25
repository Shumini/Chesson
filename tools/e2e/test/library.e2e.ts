// A library that an older build of the app wrote, opened by this one. The store's own tests have every older schema.
import { appTest, message } from '../src/app.ts';
import { until } from '../src/webdriver.ts';

// Verifies: FR-DAT-07, NFR-REL-04
appTest(
	'the games of a library from before reviews are listed, and can be reviewed',
	async (app) => {
		await (await app.get('link', message('screen_history'))).click();
		// The older build didn't know the opening.
		await app.see('Ruy Lopez: Berlin Defense');
		const game = message('games_players', { white: 'Ann', black: 'Ben' });
		const card = await app.get('button', message('games_open', { game }));
		await app.session.point(card);
		await app.session.mouseDown();
		await app.session.mouseUp();
		await until(
			'the end of the review',
			async () =>
				(await app.session.find('//*[@role="dialog"]')).length > 0 &&
				(await app.session.find('//*[@role="dialog"]//*[@role="progressbar"]')).length === 0
		);

		// It was kept: the card says how accurate both players were.
		await app.restart();
		await (await app.get('link', message('screen_history'))).click();
		await until('the accuracy on the card', async () => {
			const body = await app.session.find('//main');
			return (await Promise.all(body.map((element) => element.text()))).join(' ').includes('%');
		});
	},
	'v1-6ba358d'
);
