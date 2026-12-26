// Puzzles in the real app: Rust chooses them from a pack of four, judges the moves, and keeps the rating and the scores.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { puzzle, solve, textOf } from '../src/puzzles.ts';
import { until } from '../src/webdriver.ts';

/** The player's rating, which has a question mark as long as it is a rough estimate. */
const rating = async (app: App) => parseInt(await textOf(app, 'puzzle-rating'), 10);
const change = async (app: App) => Number((await textOf(app, 'rating-change')).replace('−', '-'));

const press = async (app: App, name: string) => (await app.get('button', message(name))).click();

/** Checks that the rating went by as much as the page says, and returns the new one. */
async function counted(app: App, before: number): Promise<number> {
	const by = await change(app);
	assert.equal(await rating(app), before + by, 'the rating changes by what is shown');
	return before + by;
}

// Verifies: FR-TAC-01, FR-TAC-02, FR-TAC-04, FR-TAC-10, FR-TAC-12, UF-05
appTest(
	'a puzzle is solved, failed and done with a hint, and the rating goes up and down',
	async (app) => {
		await (await app.get('link', message('screen_train'))).click();
		const start = await until('the first rating', () => rating(app));

		const first = await puzzle(app);
		await solve(app, first.player);
		await app.see(message('training_solved'));
		const afterSolved = await counted(app, start);
		assert.ok(afterSolved > start, `solved: ${start}, then ${afterSolved}`);

		await press(app, 'training_next');
		const second = await puzzle(app);
		await app.typeMove(second.wrong);
		await app.see(message('training_wrong_help'));
		const afterWrong = await counted(app, afterSolved);
		assert.ok(afterWrong < afterSolved, `failed: ${afterSolved}, then ${afterWrong}`);
		await press(app, 'training_retry');
		await solve(app, second.player);
		await app.see(message('training_found'));
		assert.equal(await rating(app), afterWrong, 'the right move afterwards changes nothing');

		await press(app, 'training_next');
		const third = await puzzle(app);
		await press(app, 'training_hint');
		await app.see(message('training_hint_counts'));
		const afterHint = await counted(app, afterWrong);
		assert.ok(afterHint < afterWrong, `with a hint: ${afterWrong}, then ${afterHint}`);
		await solve(app, third.player);
		await app.see(message('training_found'));

		await app.restart();
		await (await app.get('link', message('screen_train'))).click();
		await puzzle(app);
		assert.equal(await rating(app), afterHint, 'the rating after a restart');
		await (await app.get('tab', message('training_tab_progress'))).click();
		await app.see('You solved 1 of 3 puzzles, 33%.');

		await (await app.get('tab', message('training_tab_puzzle'))).click();
		await press(app, 'training_show_solution');
		await app.see(message('training_shown'));
		await press(app, 'review_analyze');
		// The solution is a line on the Analyze screen.
		await until('the moves on Analyze', async () => {
			const rows = await app.session.find(`//ol[@aria-label="${message('analysis_moves')}"]/li`);
			return rows.length > 1;
		});
	},
	{ puzzles: true }
);

/** Opens the Train screen with a puzzle rush. */
async function openRush(app: App): Promise<void> {
	await (await app.get('link', message('screen_train'))).click();
	await press(app, 'training_mode_rated');
	await app.choose('menuitemradio', message('training_mode_rush'));
	await app.see(message('rush_rules'));
}

// Verifies: FR-TAC-07, FR-TAC-12, UF-05
appTest(
	'a rush ends with the third mistake, and its best score is there after a restart',
	async (app) => {
		await openRush(app);
		const none = `${message('rush_three_minutes')} ${message('rush_no_best')}`;
		await (await app.get('button', none)).click();

		const first = await puzzle(app, message('rush_time_starts'));
		await solve(app, first.player);
		for (let mistake = 1; mistake <= 3; mistake += 1) {
			const { wrong } = await puzzle(app);
			await app.typeMove(wrong);
			if (mistake < 3) await app.see(message('rush_mistakes_of', { mistakes: `${mistake}`, most: '3' }));
		}
		await app.see(`${message('rush_over_missed')}. ${message('rush_new_best')}`);
		await app.see('1 puzzle solved');

		await app.restart();
		await openRush(app);
		const best = `${message('rush_three_minutes')} ${message('rush_best', { score: '1' })}`;
		await app.get('button', best);
	},
	{ puzzles: true }
);
