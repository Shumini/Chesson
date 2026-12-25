// The Analyze screen in the real app: the page, the commands it calls over IPC, and the Rust and Stockfish behind them.
// The move list and the squares change only after Rust has answered.
import assert from 'node:assert/strict';
import { setTimeout } from 'node:timers/promises';
import { appTest, message, occupied, type App } from '../src/app.ts';
import { Key, until } from '../src/webdriver.ts';

// Verifies: FR-ANA-09, FR-APP-16
appTest('a piece is moved by dragging it', async (app) => {
	await app.openBoard();
	await app.session.point(await app.square(occupied('e2', 'P')));
	await app.session.mouseDown();
	const target = await app.target('e4');
	await app.session.point(target);
	// Still in the hand: only letting go plays the move.
	await app.moves('');
	await app.session.mouseUp();
	await app.moves('1. e4');
	await app.square(occupied('e4', 'P'));
	await app.see(message('analysis_black_to_move'));
});

// Verifies: FR-ANA-09, FR-APP-16
appTest('a piece is moved with two clicks', async (app) => {
	await app.openBoard();
	await app.clickMove('g1', 'f3');
	await app.moves('1. Nf3');
	await app.square(occupied('f3', 'N'));
	await app.clickMove('d7', 'd5');
	await app.moves('1. Nf3 d5');
});

// Verifies: FR-ACC-02, NFR-A11Y-02
appTest('a piece is moved with the keyboard alone', async (app) => {
	await app.openBoard();
	await until('the focus on the board', async () => {
		if ((await (await app.session.focused()).role()) === 'gridcell') return true;
		await app.session.press(Key.tab);
		return false;
	});
	// The board starts on e2.
	await app.session.press(Key.enter);
	await app.target('e4');
	await app.session.press(Key.up, Key.up, Key.enter);
	await app.moves('1. e4');
	const focused = await app.session.focused();
	assert.equal(await focused.text(), occupied('e4', 'P'));
});

// Verifies: FR-APP-16
appTest('a pawn is promoted to the piece the player chooses', async (app) => {
	await app.openBoard();
	let played = '';
	for (const [i, move] of ['h4', 'g5', 'hxg5', 'h6', 'gxh6', 'Nc6', 'h7', 'd6'].entries()) {
		await app.typeMove(move);
		played += i % 2 === 0 ? ` ${i / 2 + 1}. ${move}` : ` ${move}`;
		await app.moves(played.trim());
	}
	await app.clickMove('h7', 'g8');
	await (await app.get('button', message('board_knight'))).click();
	await app.moves(`${played.trim()} 5. hxg8=N`);
	await app.square(occupied('g8', 'N'));
});

// Verifies: FR-APP-11, FR-APP-05
appTest('the analysis is there again after a restart, from the same side', async (app) => {
	await app.openBoard();
	await app.typeMove('e4');
	await app.moves('1. e4');
	// The letter works once the board has the focus, which a click on it gives, as in play.
	await app.clickMove('e7', 'e5');
	await app.moves('1. e4 e5');
	const corner = async () => (await app.session.find('//*[@role="gridcell"]'))[0]!.text();
	assert.equal(await corner(), occupied('a8', 'r'));
	await app.session.press('f');
	await until('the board to flip', async () => (await corner()) === occupied('h1', 'R'));
	// The test ends the app the hard way. Until then it has to be in the library, a moment after the last change.
	await setTimeout(1000);
	await app.restart();
	await app.openBoard();
	await app.moves('1. e4 e5');
	await app.square(occupied('e5', 'p'));
	assert.equal(await corner(), occupied('h1', 'R'));
});

appTest('undo takes back one move at a time', async (app) => {
	await app.openBoard();
	await app.typeMove('e4');
	await app.moves('1. e4');
	await app.typeMove('e5');
	await app.moves('1. e4 e5');
	const undo = await app.get('button', message('common_undo'));
	await undo.click();
	await app.moves('1. e4');
	await app.square(occupied('e7', 'p'));
	await undo.click();
	await app.moves('');
	await app.square(occupied('e2', 'P'));
});

// Verifies: FR-APP-16
appTest('a flipped board still plays the squares that are clicked', async (app) => {
	await app.openBoard();
	const corner = async () => (await app.session.find('//*[@role="gridcell"]'))[0]!.text();
	assert.equal(await corner(), occupied('a8', 'r'));
	await (await app.get('button', message('analysis_flip'))).click();
	await until('the board to flip', async () => (await corner()) === occupied('h1', 'R'));
	await app.clickMove('b1', 'c3');
	await app.moves('1. Nc3');
});

// Verifies: FR-ANA-09, FR-ACC-01
appTest('a typed move that is not legal is explained, and the next one is played', async (app) => {
	await app.openBoard();
	await app.typeMove('Ke2');
	const alert = await until('the reason', async () => (await app.session.find('//*[@role="alert"]'))[0]);
	assert.match(await alert.text(), /Ke2/);
	await app.moves('');
	const field = await app.get('combobox', message('board_type_move'));
	assert.equal(await field.property('value'), 'Ke2');

	await app.session.chord(Key.control, 'a');
	await app.typeMove('Nf3');
	await app.moves('1. Nf3');
	assert.equal((await app.session.find('//*[@role="alert"]')).length, 0);
	await until('an empty field', async () => (await field.property('value')) === '');
});

appTest('Copy FEN puts the position on the clipboard', async (app) => {
	await app.openBoard();
	await app.typeMove('e4');
	await app.moves('1. e4');
	await (await app.get('button', message('analysis_more'))).click();
	// Long enough for Stockfish to report something in the meantime, which takes the page's right to copy (ADR 0027).
	await app.session.point(await app.get('menuitem', message('analysis_copy_fen')));
	await app.session.mouseDown();
	await setTimeout(400);
	await app.session.mouseUp();
	await app.see(message('analysis_fen_copied'));
	// Pasted where the app takes long texts, because no page may read the clipboard.
	await app.session.chord(Key.control, 'o');
	const field = await app.get('textbox', message('import_or_paste'));
	await field.click();
	await app.session.chord(Key.control, 'v');
	const fen = 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1';
	await until('the pasted position', async () => (await field.property('value')) === fen);
});

// Verifies: FR-ANA-01
appTest('Stockfish says what it thinks of the position', async (app) => {
	await app.openBoard();
	const best = `//ol[@aria-label=${JSON.stringify(message('engine_best_lines'))}]/li`;
	const line = () =>
		until('a line of the engine', async () => {
			const text = await (await app.session.find(best))[0]?.text();
			return text !== undefined && text !== '' && text;
		});
	assert.match(await line(), /^[+-]?\d+\.\d+ /);
	// It follows the board, here to the end of the game.
	for (const [move, moves] of [
		['f3', '1. f3'],
		['e5', '1. f3 e5'],
		['g4', '1. f3 e5 2. g4'],
		['Qh4', '1. f3 e5 2. g4 Qh4#']
	] as const) {
		await app.typeMove(move);
		await app.moves(moves);
	}
	await app.see(message('analysis_checkmate_black_wins'));
	await app.see(message('analysis_game_over'));
});

/** Waits until the evaluation bar says that White's chance to win is in this range, and is drawn as big as it says. */
const barShows = async (app: App, least: number, most: number): Promise<void> => {
	let last = '';
	await until(`the bar between ${least} and ${most}`, async () => {
		const [bar] = await app.session.find('//*[@role="meter"]');
		const [white] = await app.session.find('//*[@role="meter"]/div');
		if (!bar || !white) return false;
		const [value, text] = [
			Number(await bar.attribute('aria-valuenow')),
			await bar.attribute('aria-valuetext')
		];
		const drawn = (100 * (await white.height())) / (await bar.height());
		last = `${text}, ${value}, drawn as ${drawn.toFixed(1)}`;
		const isEvaluated = text !== message('engine_not_evaluated');
		return isEvaluated && value >= least && value <= most && Math.abs(drawn - value) < 2;
	}).catch((e: unknown) => {
		throw new Error(`the bar is at ${last}`, { cause: e });
	});
};

// Verifies: FR-ANA-01
appTest('the evaluation bar follows the board, also while the threat is shown', async (app) => {
	await app.openBoard();
	await barShows(app, 45, 65);
	for (const [move, moves] of [
		['e4', '1. e4'],
		['e5', '1. e4 e5'],
		['Qh5', '1. e4 e5 2. Qh5'],
		['Nc6', '1. e4 e5 2. Qh5 Nc6']
	] as const) {
		await app.typeMove(move);
		await app.moves(moves);
	}
	await barShows(app, 35, 60);
	// The queen is lost for a pawn.
	await app.typeMove('Qxf7');
	await barShows(app, 0, 10);
	const previous = await app.get('button', message('analysis_previous'));
	await previous.click();
	await barShows(app, 35, 60);

	await (await app.get('button', message('engine_threat'))).click();
	const threats = `//ol[@aria-label=${JSON.stringify(message('engine_best_threats'))}]`;
	await until('the threats', async () => (await app.session.find(threats)).length > 0);
	await barShows(app, 35, 60);
	await (await app.get('button', message('analysis_last'))).click();
	await barShows(app, 0, 10);
	await previous.click();
	await barShows(app, 35, 60);

	await (await app.get('button', message('analysis_last'))).click();
	await setTimeout(1000);
	await app.restart();
	await (await app.get('link', message('screen_analyze'))).click();
	await barShows(app, 0, 10);
});

// Verifies: FR-ANA-02
appTest('in the position editor only the piece that is dragged moves', async (app) => {
	await app.openBoard();
	await (await app.get('button', message('analysis_set_up'))).click();
	await app.get('grid', message('setup_board'));
	// No castling: the rook stays where it is.
	await app.drag(occupied('g1', 'N'), 'h3, ');
	await app.drag(occupied('f1', 'B'), 'a6, ');
	await app.drag(occupied('e1', 'K'), 'g1, ');
	await app.square(occupied('g1', 'K'));
	await app.square(occupied('h1', 'R'));
	await app.square(message('speech_empty_square', { square: 'f1' }));
	// No en passant: a pawn beside it stays too.
	await app.drag(occupied('d7', 'p'), 'd5, ');
	await app.drag(occupied('e2', 'P'), 'e5, ');
	await app.drag(occupied('e5', 'P'), 'd6, ');
	await app.square(occupied('d6', 'P'));
	await app.square(occupied('d5', 'p'));
	await app.square(message('speech_empty_square', { square: 'e5' }));
});
