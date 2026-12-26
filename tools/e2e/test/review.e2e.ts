// The review of a game in the real app: from the pasted text to what Stockfish and the scoring make of it.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { until } from '../src/webdriver.ts';

const PGN =
	'[White "Ann"] [Black "Ben"] [Result "0-1"] 1. e4 e5 2. Nf3 Nc6 3. g4 d5 4. g5 dxe4 5. Ng1 Bc5 0-1';
const GAME = message('games_players', { white: 'Ann', black: 'Ben' });

/** Waits until the reviewed game is open and says how accurate both players were. */
async function accuracies(app: App): Promise<number[]> {
	return until('the accuracy of both players', async () => {
		const found = await app.session.find('//*[@data-slot="accuracy"]');
		const percents = (await Promise.all(found.map((element) => element.text()))).map(parseFloat);
		return percents.length === 2 && percents.every((percent) => percent > 0) && percents;
	});
}

/** Imports pasted games, and goes to the list. */
async function importGames(app: App, pgn: string, button: string): Promise<void> {
	await (await app.get('button', message('action_import_games'))).click();
	await (await app.get('textbox', message('import_or_paste'))).type(pgn);
	await (await app.get('button', message('import_use_text'))).click();
	await (await app.get('button', button)).click();
	await (await app.get('button', message('import_see_games'))).click();
	await until(
		'the import to close',
		async () => (await app.session.find('//*[@role="dialog"]')).length === 0
	);
}

/** Presses the card of a game in the list, in the middle, where its score is. */
async function openGame(app: App, game: string): Promise<void> {
	const card = await app.get('button', message('games_open', { game }));
	await app.session.point(card);
	await app.session.mouseDown();
	await app.session.mouseUp();
}

async function importAndOpen(app: App, pgn: string): Promise<void> {
	await importGames(app, pgn, 'Import 1 game');
	await openGame(app, GAME);
}

/** Goes on from the recap in front of the review, once it is complete, to the summary. */
async function goOn(app: App): Promise<void> {
	await app.see(message('recap_won', { name: 'Ben' }));
	await until(
		'the end of the review',
		async () => (await app.session.find('//*[@role="dialog"]//*[@role="progressbar"]')).length === 0
	);
	await (await app.get('button', message('recap_start'))).click();
	await until('the recap to close', async () => (await app.session.find('//*[@role="dialog"]')).length === 0);
	await (await app.get('tab', message('review_summary'))).click();
}

/** Goes to the critical moment with the greatest loss, and waits until the page says what was wrong with the move. */
async function worstMistake(app: App): Promise<string> {
	const heading = JSON.stringify(message('review_moments'));
	const [first] = await app.session.find(`//section[h2[normalize-space()=${heading}]]/ol/li[1]/button`);
	await first!.click();
	return until('what was wrong with the move', async () => {
		const [found] = await app.session.find('//*[@data-slot="explanation"]');
		return (await found?.text())?.trim();
	});
}

/** The moves that arrows on the board show. */
async function arrows(app: App): Promise<number> {
	return (await app.session.find('//*[@data-slot="board-arrow"]')).length;
}

// Verifies: FR-REV-01, FR-REV-04, FR-REV-06, FR-REV-07, FR-REV-22, FR-REV-24, FR-REV-25
appTest('a pasted game is reviewed, and the review is there again after a restart', async (app) => {
	await importAndOpen(app, PGN);
	await goOn(app);
	const [white, black] = await accuracies(app);
	assert.ok(white! < black!, `White gave up a pawn: ${white}, ${black}`);
	await app.see(message('review_moments'));
	const mistake = await worstMistake(app);
	await until('the arrows for the mistake', async () => (await arrows(app)) > 0);
	await (await app.get('button', message('engine_arrows'))).click();
	await until('the arrows to go', async () => (await arrows(app)) === 0);

	await app.restart();
	// The game that was open is on Review again, and History has the way back to it.
	await app.get('tab', message('review_summary'));
	await (await app.get('link', message('screen_history'))).click();
	await (await app.get('button', message('review_continue'))).click();
	await (await app.get('tab', message('review_summary'))).click();
	assert.deepEqual(await accuracies(app), [white, black]);
	assert.equal(await worstMistake(app), mistake);
	assert.equal(await arrows(app), 0, 'the arrows stay hidden');
	await (await app.get('button', message('engine_arrows'))).click();
	await until('the arrows to come back', async () => (await arrows(app)) > 0);
});

/** Waits for the button that says that this review is shown. */
async function reviewShown(app: App, name: string, seconds?: number): Promise<void> {
	const label = message('common_name_of_setting', { name: message('review_shown') });
	await app.get('button', `${label} ${name}`, seconds);
}

/** With so few moves, a second for each one is soon over. */
const SHORT = '[White "Ann"] [Black "Ben"] [Result "0-1"] 1. f3 e5 2. g4 Qh4# 0-1';

// Verifies: FR-REV-10
appTest('a deeper review is kept beside the quick one, and shown first', async (app) => {
	const quick = message('review_quick');
	const label = message('common_name_of_setting', { name: message('review_shown') });
	await importAndOpen(app, SHORT);
	await goOn(app);
	await (await app.get('button', `${label} ${quick}`)).click();
	await app.choose('menuitem', message('review_deeper'));
	await (await app.get('radio', '1 second per position')).click();
	await (await app.get('button', message('review_deeper_start'))).click();
	await app.see(message('review_deeper_ready'));
	await reviewShown(app, '1 second per position');

	await app.restart();
	await (await app.get('button', `${label} 1 second per position`)).click();
	await app.choose('menuitemradio', quick);
	await reviewShown(app, quick);
});

// Verifies: FR-REV-11, UF-11, NFR-REL-06
appTest('all games are reviewed deeper at once, and that goes on after a restart', async (app) => {
	const whites = ['Ann', 'Cid', 'Eve'];
	const pgn = whites.map((white) => SHORT.replace('Ann', white)).join('\n\n');
	await importGames(app, pgn, 'Import 3 games');
	await (await app.get('button', message('games_select'))).click();
	await (await app.get('button', 'Select all 3')).click();
	await app.see('3 games selected');
	await (await app.get('button', message('review_many'))).click();
	await (await app.get('radio', '1 second per position')).click();
	await (await app.get('button', message('review_deeper_start'))).click();
	await app.see('3 games are analyzed in the background.');
	await app.get('button', message('games_select'));

	await app.restart();
	// The newest one is the first that is ready.
	for (const white of whites.toReversed()) {
		await (await app.get('link', message('screen_history'))).click();
		await openGame(app, message('games_players', { white, black: 'Ben' }));
		await goOn(app);
		await reviewShown(app, '1 second per position', 30);
	}
});

/** White doesn't take the knight back, which only the queen can do. */
const MISTAKE =
	'[White "Ann"] [Black "Ben"] [Result "0-1"] 1. e4 e5 2. Nf3 Nc6 3. d4 exd4 4. Nxd4 Nxd4 5. Bc4 Ne6 0-1';

/** Opens the player's own mistakes on the Train screen. */
async function openMistakes(app: App): Promise<void> {
	await (await app.get('link', message('screen_train'))).click();
	await (await app.get('button', message('training_mode_rated'))).click();
	await app.choose('menuitemradio', message('training_mode_mistakes'));
}

// Verifies: FR-TAC-05, FR-TAC-12, UF-06
appTest(
	'a mistake in a reviewed game becomes a puzzle, once the app knows who the player is',
	async (app) => {
		await importAndOpen(app, MISTAKE);
		await goOn(app);

		await openMistakes(app);
		await (await app.get('link', message('mistakes_open_profile'))).click();
		await (await app.get('textbox', message('profile_name'))).type('Ann');
		await (await app.get('button', message('profile_save'))).click();
		await app.see(message('profile_name_saved'));
		await until('the message to go', async () => {
			const saved = `//*[normalize-space()=${JSON.stringify(message('profile_name_saved'))}]`;
			return (await app.session.find(saved)).length === 0;
		});

		await (await app.get('link', message('screen_train'))).click();
		await app.see(message('mistakes_game', { opponent: 'Ben' }));
		await app.see(message('mistakes_solved_of', { solved: '0', count: '1' }));
		await app.typeMove('Qxd4');
		await app.see(message('training_solved'));
		await app.see(message('mistakes_solved_of', { solved: '1', count: '1' }));
		const lesson = await until('what was played in the game', async () => {
			const [found] = await app.session.find('//*[@data-slot="lesson"]');
			return (await found?.text())?.trim();
		});
		assert.match(lesson, /^In the game you played .*c4, a blunder\./);
		await (await app.get('button', message('mistakes_show_in_review'))).click();
		await app.get('tab', message('review_summary'));

		await app.restart();
		await openMistakes(app);
		await app.see(message('mistakes_solved_of', { solved: '1', count: '1' }));
	}
);
