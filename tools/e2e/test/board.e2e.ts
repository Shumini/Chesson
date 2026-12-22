// The analysis board in the real app: the page, the commands it calls over IPC, and the Rust behind them. The move
// list and the squares change only after Rust has answered.
import assert from 'node:assert/strict';
import { appTest, message, occupied } from '../src/app.ts';
import { Key, until } from '../src/webdriver.ts';

// Verifies: FR-ANA-09, FR-APP-16
appTest('a piece is moved by dragging it', async (app) => {
	await app.openBoard();
	await app.session.point(await app.square(occupied('e2', 'P')));
	await app.session.mouseDown();
	const target = await app.target('e4');
	await app.session.point(target);
	// Still in the hand: only letting go plays the move.
	await app.see(message('analysis_no_moves'));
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
	await app.see(message('analysis_no_moves'));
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
	await app.see(message('analysis_no_moves'));
	const field = await app.get('textbox', message('board_type_move'));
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
	await (await app.get('button', message('analysis_copy_fen'))).click();
	await app.see(message('analysis_fen_copied'));
	// Pasted where the app takes long texts, because no page may read the clipboard.
	await app.session.chord(Key.control, 'o');
	const field = await app.get('textbox', message('import_or_paste'));
	await field.click();
	await app.session.chord(Key.control, 'v');
	const fen = 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1';
	await until('the pasted position', async () => (await field.property('value')) === fen);
});
