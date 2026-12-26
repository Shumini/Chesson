// Games in the library, and whose they are.
import { message, type App } from './app.ts';
import { until } from './webdriver.ts';

/** Imports pasted games from Today, which asks for some while there are none, and goes to the list. */
export async function importGames(app: App, pgn: string, button: string): Promise<void> {
	await (await app.get('button', message('today_add_games_button'))).click();
	await (await app.get('textbox', message('import_or_paste'))).type(pgn);
	await (await app.get('button', message('import_use_text'))).click();
	await (await app.get('button', button)).click();
	await (await app.get('button', message('import_see_games'))).click();
	await until(
		'the import to close',
		async () => (await app.session.find('//*[@role="dialog"]')).length === 0
	);
}

/** Tells the app the player's name, on their profile in Settings. */
export async function nameMe(app: App, name: string): Promise<void> {
	await (await app.get('textbox', message('profile_name'))).type(name);
	await (await app.get('button', message('profile_save'))).click();
	await app.see(message('profile_name_saved'));
	await until('the message to go', async () => {
		const saved = `//*[normalize-space()=${JSON.stringify(message('profile_name_saved'))}]`;
		return (await app.session.find(saved)).length === 0;
	});
}
