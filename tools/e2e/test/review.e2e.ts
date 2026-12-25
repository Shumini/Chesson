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

/** Presses the card of the game in the list, in its middle, where its score is. */
async function openGame(app: App): Promise<void> {
	const card = await app.get('button', message('games_open', { game: GAME }));
	await until(
		'the import to close',
		async () => (await app.session.find('//*[@role="dialog"]')).length === 0
	);
	await app.session.point(card);
	await app.session.mouseDown();
	await app.session.mouseUp();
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
	await (await app.get('button', message('action_import_games'))).click();
	await (await app.get('textbox', message('import_or_paste'))).type(PGN);
	await (await app.get('button', message('import_use_text'))).click();
	await (await app.get('button', 'Import 1 game')).click();
	await (await app.get('button', message('import_see_games'))).click();
	await openGame(app);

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
