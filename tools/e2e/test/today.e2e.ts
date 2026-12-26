// The plan of the day in the real app: Rust chooses the tasks, counts what the player does, and keeps it.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { importGames, nameMe } from '../src/games.ts';
import { puzzle, solve } from '../src/puzzles.ts';
import { until } from '../src/webdriver.ts';

const RUSH = message('today_task_rush', { time: '5 minutes' });

/** The button that begins with a task, goes on with it or takes another one for it. */
const button = (app: App, action: string, task: string) =>
	app.get('button', message('today_action_for', { action: message(action), task }));
const press = async (app: App, name: string) => (await app.get('button', message(name))).click();
const soFar = (done: number, count: number) =>
	message('today_so_far', { done: `${done}`, count: `${count}` });

/** What the tasks on Today are called. */
async function tasks(app: App): Promise<string[]> {
	return until('the tasks of the day', async () => {
		const titles = await app.session.find('//*[@data-slot="task-card"]//h3');
		return titles.length > 0 && Promise.all(titles.map((title) => title.text()));
	});
}

// Verifies: FR-TOD-01, FR-TOD-03, FR-TOD-04, FR-TOD-05, UF-04
appTest(
	'a task is left midway and gone on with after a restart, another one is swapped, and a third one is finished',
	async (app) => {
		const [puzzles, theme, rush] = await tasks(app);
		assert.equal(puzzles, 'Solve 13 puzzles');
		assert.equal(rush, RUSH);

		await (await button(app, 'today_start', puzzles!)).click();
		await app.see(soFar(0, 13));
		const first = await puzzle(app);
		await solve(app, first.player);
		await app.see(soFar(1, 13));
		await press(app, 'today_exit');
		await app.see(soFar(1, 13));

		await app.restart();
		assert.deepEqual(await tasks(app), [puzzles, theme, rush], 'the plan stays for the day');
		await app.see(soFar(1, 13));
		await (await button(app, 'today_replace', theme!)).click();
		const swapped = await until('another task', async () => {
			const now = await tasks(app);
			return now[1] !== theme && now;
		});
		assert.deepEqual([swapped[0], swapped[2]], [puzzles, rush], 'the others stay');

		await (await button(app, 'today_go_on', puzzles!)).click();
		await app.see(soFar(1, 13));
		await press(app, 'today_exit');

		await (await button(app, 'today_start', RUSH)).click();
		await (await app.get('button', `${message('rush_five_minutes')} ${message('rush_no_best')}`)).click();
		for (let mistake = 1; mistake <= 3; mistake += 1) {
			const { wrong } = await puzzle(app, message(mistake === 1 ? 'rush_time_starts' : 'training_find_best'));
			await app.typeMove(wrong);
			if (mistake < 3) await app.see(message('rush_mistakes_of', { mistakes: `${mistake}`, most: '3' }));
		}
		await press(app, 'today_finish');
		await app.see(message('today_result'));
		await press(app, 'today_back');
		await app.see(message('today_progress', { done: '1', count: '3', minutes: '30' }));
	},
	{ puzzles: true }
);

/** The queen that White loses is the key moment. */
const LOST =
	'[White "Ann"] [Black "Ben"] [Result "0-1"] 1. e4 e5 2. Nf3 Nc6 3. d4 exd4 4. Nxd4 Nxd4 5. Bc4 Ne6 0-1';

// Verifies: FR-TOD-02, FR-TOD-03, FR-TOD-06, FR-TOD-07, UF-04
appTest('the first game becomes a task, and its result leads on to the next one', async (app) => {
	const start = await tasks(app);
	await (await app.get('link', message('screen_settings'))).click();
	await nameMe(app, 'Ann');
	await (await app.get('link', message('screen_today'))).click();
	await importGames(app, LOST, 'Import 1 game');
	await (await app.get('link', message('screen_today'))).click();

	const review = message('today_task_review', { opponent: 'Ben' });
	const [first] = await tasks(app);
	assert.ok(!start.includes(review));
	assert.equal(first, review);
	const percent = await until('the accuracy in the latest game', async () => {
		const [card] = await app.session.find('//*[@data-slot="latest-game-card"]');
		return /Accuracy (\d+)%/.exec((await card?.text()) ?? '')?.[1];
	});
	await app.see(message('today_reason_accuracy', { percent }));
	await app.see(message('today_key_moment'));

	await (await button(app, 'today_start', review)).click();
	await press(app, 'recap_start');
	await until('the recap to close', async () => (await app.session.find('//*[@role="dialog"]')).length === 0);
	await press(app, 'today_finish');
	await app.see(message('today_result'));
	await app.see(`${percent}%`);
	await press(app, 'today_back');
	await app.see(message('today_progress', { done: '1', count: '3', minutes: '30' }));
});

// Verifies: FR-TOD-08
appTest(
	'the puzzle of the day is solved once',
	async (app) => {
		await press(app, 'today_daily_solve');
		const { player } = await puzzle(app);
		// Train says what it is.
		await app.see(message('today_daily'));
		await solve(app, player);
		await app.see(message('training_solved'));
		await app.restart();
		// It opens on the screen that the player left.
		await (await app.get('link', message('screen_today'))).click();
		await app.see(message('today_daily_next'));
		await app.see(message('today_daily_solved'));
		await tasks(app);
		await app.see(message('today_progress', { done: '0', count: '3', minutes: '30' }));
	},
	{ puzzles: true }
);
