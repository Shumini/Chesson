// Settings in the real app: what the player chooses there works at once, and is still there the next time.
import assert from 'node:assert/strict';
import { appTest, message, type App } from '../src/app.ts';
import { until } from '../src/webdriver.ts';

/** Opens a section of Settings by its name in the index. */
async function openSettings(app: App, section: string): Promise<void> {
	await (await app.get('link', message('screen_settings'))).click();
	await (await app.get('link', message(section))).click();
}

/** Opens the choices of a setting, whose button says what is chosen now, and takes one. */
async function choose(app: App, setting: string, now: string, choice: string): Promise<void> {
	await (await app.get('button', `${message('common_name_of_setting', { name: setting })} ${now}`)).click();
	const option = await until(`the choice "${choice}"`, async () => {
		const [found] = await app.session.find(
			`//*[@role="menuitemradio"][normalize-space()=${JSON.stringify(choice)}]`
		);
		return found;
	});
	await option.click();
	// Until the menu is gone, nothing else can be clicked.
	await until('the menu to close', async () => (await app.session.find('//*[@role="menu"]')).length === 0);
}

// Verifies: FR-APP-09, FR-APP-11, FR-UI-01
appTest('settings work at once and survive a restart', async (app) => {
	await openSettings(app, 'board_settings_title');
	const theme = message('board_theme_maple');
	const maple = await until('the Maple board to choose', async () => {
		return (await app.session.find(`//label[normalize-space()=${JSON.stringify(theme)}]`))[0];
	});
	await maple.click();
	await openSettings(app, 'engine_title');
	await choose(app, message('engine_time_limit'), '30 seconds', '1 minute');
	await app.get(
		'button',
		`${message('common_name_of_setting', { name: message('engine_time_limit') })} 1 minute`
	);

	const onMaple = () =>
		until('the Maple board', async () => {
			const boards = await app.session.find('//*[@data-board="maple"]//*[@data-slot="chessboard"]');
			return boards.length > 0;
		});
	await app.openBoard();
	await onMaple();

	await app.restart();
	await app.openBoard();
	await onMaple();
	// Settings opens at the section that was open last, also after a restart.
	await (await app.get('link', message('screen_settings'))).click();
	await app.get(
		'button',
		`${message('common_name_of_setting', { name: message('engine_time_limit') })} 1 minute`
	);
});

// Verifies: NFR-USE-08, FR-APP-13
appTest('the help explains the app and shows a report of what it did', async (app) => {
	await (await app.get('button', message('help_title'))).click();
	await app.see(message('help_today_swap'));
	await (await app.get('button', message('report_title'))).click();
	await app.get('button', message('report_save'));
	/** What is in a part of the report, once it is there. */
	const textOf = (part: string) =>
		until(`the part ${part}`, async () => {
			const [summary] = await app.session.find(`//summary[contains(normalize-space(),"${part}")]`);
			if (!summary) return undefined;
			await summary.click();
			const [text] = await app.session.find(`//details[@open]/p`);
			const words = await text?.text();
			await summary.click();
			return words || undefined;
		});
	assert.match(await textOf('versions.txt'), /Engine: Stockfish \d+/);
	assert.match(await textOf('.log'), /the app starts/i);
});

// Verifies: FR-DAT-09
appTest('Settings names the file with all of the data', async (app) => {
	await openSettings(app, 'data_title');
	const path = await until('the path', async () => {
		const [found] = await app.session.find(`//dt[.="${message('data_file')}"]/following-sibling::dd`);
		return found && (await found.text());
	});
	assert.match(path, /\/app\.chesson\.desktop\/library\.sqlite$/);
	await app.get('button', message('data_open_folder'));
});

// Verifies: FR-APP-15, NFR-LEG-01
appTest('Settings names the engine and has the licence of everything in the app', async (app) => {
	await openSettings(app, 'about_title');
	// The engine says itself what it is called.
	await until('the engine', async () => (await app.session.find('//dd[starts-with(., "Stockfish ")]'))[0]);
	await app.get('button', message('about_source_code'));
	await (await app.get('button', message('about_licences'))).click();
	const names = await until('the licences', async () => {
		const found = await app.session.find('//details/summary');
		return found.length > 0 ? found : undefined;
	});
	assert.ok(names.length > 300, `only ${names.length} licences`);
	await names[0]!.click();
	await until('the text of the GPL', async () => {
		return (await app.session.find('//details//p[contains(., "GNU GENERAL PUBLIC LICENSE")]'))[0];
	});
});
