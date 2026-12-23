// The review of a game in the real app: from the pasted text to what Stockfish and the scoring make of it.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { Key, until } from '../src/webdriver.ts';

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

// Verifies: FR-REV-01, FR-REV-04, FR-REV-06
appTest('a pasted game is reviewed, and the review is there again after a restart', async (app) => {
	await app.session.chord(Key.control, 'o');
	await (await app.get('textbox', message('import_or_paste'))).type(PGN);
	await (await app.get('button', message('import_use_text'))).click();
	await (await app.get('button', 'Import 1 game')).click();
	await (await app.get('button', message('import_see_games'))).click();
	await (await app.get('button', message('games_open', { game: GAME }))).click();

	const [white, black] = await accuracies(app);
	assert.ok(white! < black!, `White gave up a pawn: ${white}, ${black}`);
	await app.see(message('review_moments'));

	await app.restart();
	await (await app.get('link', message('screen_review'))).click();
	await (await app.get('button', message('games_open', { game: GAME }))).click();
	assert.deepEqual(await accuracies(app), [white, black]);
});
