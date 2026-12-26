// Playing the puzzles of the small pack that the tests bring along (`crates/puzzles/examples/test_pack.rs`).
import assert from 'node:assert/strict';
import { message, type App } from './app.ts';
import { until } from './webdriver.ts';

/** What follows the opponent's first move, which tells the puzzles apart: the moves to the solution, and a wrong one. */
const PUZZLES: Record<string, { player: string[]; wrong: string }> = {
	'16... bxc5': { player: ['Bxg4', 'Qxg4'], wrong: 'Kh1' },
	'64. Rf7': { player: ['Re5+', 'Rxe6'], wrong: 'Kh3' },
	'27. Qd6': { player: ['Rd8', 'Bxd8'], wrong: 'Kh8' },
	'24... Bxg3': { player: ['Rxe7', 'Nc1', 'Qxc1'], wrong: 'hxg3' }
};

/** Waits for a text in the first element with this `data-slot`. */
export async function textOf(app: App, slot: string): Promise<string> {
	return until(`the text of ${slot}`, async () => {
		const [found] = await app.session.find(`//*[@data-slot="${slot}"]`);
		return (await found?.text())?.trim();
	});
}

/** Waits for a new puzzle, and says how it goes. `text` is what the player is told to do. */
export async function puzzle(app: App, text = message('training_find_best')) {
	await app.see(text);
	const first = await until("the opponent's move", async () => {
		const [move] = await app.session.find(`//ol[@aria-label="${message('training_moves')}"]/li`);
		return (await move?.text())?.trim();
	});
	const found = PUZZLES[first];
	assert.ok(found, `a puzzle that begins with ${first}`);
	return found;
}

/** Types the moves of the solution. The opponent answers each but the last. */
export async function solve(app: App, player: string[]): Promise<void> {
	for (const [i, move] of player.entries()) {
		await app.typeMove(move);
		if (i + 1 < player.length) await app.see(message('training_right_go_on'));
		// The next move is asked for once the field is empty again.
		if (i + 1 < player.length) {
			const field = await app.get('combobox', message('board_type_move'));
			await until('the empty field', async () => (await field.property('value')) === '');
		}
	}
}
