// `pnpm measure`: how fast the release build is on this computer (NFR-PERF-01, NFR-PERF-03, NFR-PERF-09). It prints
// what it measured and fails what is over its budget. The budgets are for the reference machine (A-1), so CI doesn't run
// it. How to use it: docs/specs/speed.md.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { until } from '../src/webdriver.ts';

/** Says what was measured, and fails if it is too much. */
function report(what: string, measured: number, budget: number, unit = 'ms'): void {
	console.log(`${what}: ${measured.toFixed(1)} ${unit}, at most ${budget} ${unit}`);
	assert.ok(measured <= budget, `${what} takes ${measured.toFixed(1)} ${unit} and not ${budget} ${unit}`);
}

/** The value that 99 of 100 are not above. */
function percentile99(values: number[]): number {
	const sorted = values.toSorted((a, b) => a - b);
	return sorted[Math.ceil(sorted.length * 0.99) - 1]!;
}

/**
 * How long a frame may take: 16.7 ms and half of that. A screen of 60 Hz has frames of exactly 16.7 ms, which the clock
 * of the page rounds up or down, and a frame that comes too late takes two of them.
 */
const FRAME = 25;

/** Notes how long each frame takes, from now until the page is asked for them. */
const COUNT_FRAMES = `
	window.frames99 = [];
	let last = performance.now();
	const next = () => {
		const now = performance.now();
		window.frames99.push(now - last);
		last = now;
		requestAnimationFrame(next);
	};
	requestAnimationFrame(next);`;

// Verifies: NFR-PERF-01
appTest('the start', async (app) => {
	const times: number[] = [];
	for (let i = 0; i < 5; i += 1) {
		await app.restart();
		await app.get('link', message('screen_analyze'));
		const { parts } = await app.session.run<{ parts: { text: string }[] }>(
			`return window.__TAURI_INTERNALS__.invoke('look_at_report', { engine: '' });`
		);
		const log = parts.map(({ text }) => text).join('\n');
		const moment = (line: string) => {
			const found = [...log.matchAll(new RegExp(`^(\\S+Z) .*${line}`, 'gm'))].at(-1)?.[1];
			assert.ok(found, `the log says when ${line}`);
			return Date.parse(found);
		};
		times.push(moment('the window shows its page') - moment('the app starts'));
	}
	console.log(`Starts: ${times.join(', ')} ms`);
	report('A start, the slowest of five', Math.max(...times), 1000);
});

/** Drags a piece and waits until the move is in the list. Says when the board changed after the drop. */
async function drop(app: App, from: string, to: string, moves: string): Promise<number> {
	await app.session.run(`
		window.dropped = new Promise((resolve) => {
			const board = document.querySelector('cg-board');
			let at = 0;
			const changed = new MutationObserver(() => {
				// The next frame shows it.
				if (at > 0) requestAnimationFrame(() => resolve(performance.now() - at));
				if (at > 0) changed.disconnect();
			});
			addEventListener('mouseup', () => (at = performance.now()), { capture: true, once: true });
			changed.observe(board, { childList: true, subtree: true, attributes: true });
		});`);
	await app.drag(from, `${to}, empty`);
	await app.moves(moves);
	return app.session.run<number>('return window.dropped;');
}

// Verifies: NFR-PERF-03, NFR-PERF-09
appTest('moves on the board', async (app) => {
	await app.openBoard();
	await app.session.run(COUNT_FRAMES);
	const drops = [
		await drop(app, 'e2, white pawn', 'e4', '1. e4'),
		await drop(app, 'e7, black pawn', 'e5', '1. e4 e5'),
		await drop(app, 'g1, white knight', 'f3', '1. e4 e5 2. Nf3'),
		await drop(app, 'b8, black knight', 'c6', '1. e4 e5 2. Nf3 Nc6'),
		await drop(app, 'f1, white bishop', 'b5', '1. e4 e5 2. Nf3 Nc6 3. Bb5')
	];
	const frames = await app.session.run<number[]>('return window.frames99;');
	report('From a drop to the new board, the slowest of five', Math.max(...drops), 50);
	report('A frame while pieces are dragged, 99 of 100', percentile99(frames), FRAME);
});

/** Games with other players, dates and results, so that each row is one of its own. */
const GAMES = `
	const games = [];
	for (let i = 0; i < 50000; i += 1) {
		const day = String(1 + (i % 28)).padStart(2, '0');
		const month = String(1 + (i % 12)).padStart(2, '0');
		games.push('[White "Player ' + i + '"]\\n[Black "Ben"]\\n[Date "' + (2000 + (i % 25)) + '.' + month + '.' + day +
			'"]\\n[Round "' + i + '"]\\n[Result "' + (i % 3 ? '1-0' : '0-1') + '"]\\n\\n1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 ' +
			(i % 3 ? '1-0' : '0-1'));
	}
	return window.__TAURI_INTERNALS__.invoke('offer_import_text', { text: games.join('\\n\\n') });`;

// Verifies: NFR-PERF-03, FR-DB-01
appTest('the list of 50,000 games', async (app) => {
	await app.session.run(GAMES);
	await (await app.get('button', message('today_add_games_button'))).click();
	await (await app.get('button', 'Import 50,000 games', 60)).click();
	await (await app.get('button', message('import_see_games'), 90)).click();
	await until('the list', async () => {
		return app.session.run<boolean>(
			`return [...document.querySelectorAll('main *')].some((e) => e.scrollHeight > 1000000);`
		);
	});
	await app.session.run(`
		const list = [...document.querySelectorAll('main *')].find((e) => e.scrollHeight > 1000000);
		const scroll = () => {
			// As fast as a hard turn of the wheel.
			list.scrollTop += 100;
			requestAnimationFrame(scroll);
		};
		${COUNT_FRAMES}
		requestAnimationFrame(scroll);`);
	const frames = await until(
		'ten seconds of frames',
		async () => {
			const all = await app.session.run<number[]>('return window.frames99;');
			return all.reduce((sum, time) => sum + time, 0) >= 10_000 && all;
		},
		20
	);
	report('A frame while 50,000 games scroll, 99 of 100', percentile99(frames), FRAME);
});
