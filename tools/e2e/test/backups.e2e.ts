// Backups in the real app: it makes them by itself, and starts again to restore one.
import assert from 'node:assert/strict';
import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { appTest, message, type App } from '../src/app.ts';
import { importGames } from '../src/games.ts';
import { until, type Element } from '../src/webdriver.ts';

const FIRST = '[White "Ann"]\n[Black "Ben"]\n[Date "2026.12.01"]\n\n1. e4 e5 2. Nf3 *';

async function openData(app: App): Promise<void> {
	await (await app.get('link', message('screen_settings'))).click();
	await (await app.get('link', message('data_title'))).click();
}

/** Where the library is. */
async function library(app: App): Promise<string> {
	await openData(app);
	return until('the path', async () => {
		const [found] = await app.session.find(`//dt[.="${message('data_file')}"]/following-sibling::dd`);
		return found && (await found.text());
	});
}

/** Waits for the button that restores a backup on this computer. */
const restoreButton = (app: App): Promise<Element> =>
	until('a backup', async () => {
		const [found] = await app.session.find(
			`//ul[@aria-label=${JSON.stringify(message('backup_list'))}]//button`
		);
		return found;
	});

/** Agrees to restore the backup. The app then ends and starts again by itself, which WebDriver can't follow. */
async function restore(app: App): Promise<void> {
	await app.see(message('backup_preview_title'));
	await (await app.get('button', message('backup_restore_now'))).click();
	await app.followRestart();
}

// Verifies: FR-DAT-03, FR-DAT-04, UF-16
appTest('a daily backup is made and restored', async (app) => {
	await importGames(app, FIRST, 'Import 1 game');
	// The next day begins with a backup, if there is something to back up.
	await app.restart();
	await openData(app);
	await restoreButton(app);
	// What the player does since then is replaced.
	await (await app.get('link', message('settings_profile'))).click();
	const name = () => app.get('textbox', message('profile_name'));
	await (await name()).type('Anna');
	await (await app.get('button', message('profile_save'))).click();
	await app.see(message('profile_name_saved'));

	await openData(app);
	await (await restoreButton(app)).click();
	await restore(app);
	await openData(app);
	await until('what was there before', async () => {
		const rows = await app.session.find(`//ul[@aria-label=${JSON.stringify(message('backup_list'))}]/li`);
		return rows.length === 2;
	});
	await (await app.get('link', message('settings_profile'))).click();
	assert.equal(await (await name()).property('value'), '');
});

// Verifies: NFR-REL-08, UF-16
appTest('a damaged library gives way to the latest backup', async (app) => {
	await importGames(app, FIRST, 'Import 1 game');
	await app.restart();
	const file = await library(app);
	await restoreButton(app);
	await app.restart(() => writeFile(file, 'not a library any more'));
	await app.see(message('recovery_damaged'));
	await (await app.get('button', message('recovery_restore'))).click();
	await restore(app);
	await openData(app);
	await restoreButton(app);
});

// Verifies: FR-DAT-06, FR-APP-14, NFR-PRIV-02
appTest('everything is deleted, and the app starts as if it was new', async (app) => {
	await importGames(app, FIRST, 'Import 1 game');
	await app.restart();
	const folder = dirname(await library(app));
	await restoreButton(app);
	const before = await readdir(folder);
	assert.ok(before.includes('backups') && before.includes('logs'), `${before}`);
	await writeFile(join(folder, 'left-by-an-old-version'), '');

	await (await app.get('button', message('erase_ask'))).click();
	await app.see(message('erase_question'));
	await (await app.get('checkbox', message('erase_backups'))).click();
	const word = message('erase_word');
	await (await app.get('textbox', message('erase_type_word', { word }))).type(word);
	await (await app.get('button', message('erase_now'))).click();
	await app.followRestart();

	await app.skipFirstStart();
	const after = await readdir(folder);
	assert.ok(!after.includes('backups') && !after.includes('left-by-an-old-version'), `${after}`);
	await (await app.get('link', message('screen_history'))).click();
	await app.see(message('screen_history_empty'));
});

// Verifies: FR-DAT-09
appTest('the library moves to another folder and back', async (app) => {
	await importGames(app, FIRST, 'Import 1 game');
	const file = await library(app);
	const other = join(dirname(file), '..', 'chess');
	// WebDriver can't use the system's dialog for folders, so this is what Chesson notes once the player has chosen.
	await app.restart(async () => {
		await mkdir(other);
		await writeFile(join(dirname(file), 'move-to'), other);
	});
	await app.see(message('move_done'));
	assert.equal(await library(app), join(other, 'library.sqlite'));
	assert.ok(!(await readdir(dirname(file))).includes('library.sqlite'));

	await (await app.get('button', message('data_move_back'))).click();
	await app.see(message('move_title'));
	await (await app.get('button', message('move_now'))).click();
	await app.followRestart();
	assert.equal(await library(app), file);
	assert.deepEqual(await readdir(other), []);
	await (await app.get('link', message('screen_history'))).click();
	await app.see('Ann');
});

// Verifies: UF-15
appTest('after an update there is a backup, and what is new is shown once', async (app) => {
	await importGames(app, FIRST, 'Import 1 game');
	const updates = join(dirname(await library(app)), 'updates', 'updates.json');
	// The tests have no older version to update, so this is what one leaves behind.
	await app.restart(async () => {
		const kept = JSON.parse(await readFile(updates, 'utf8')) as object;
		await writeFile(updates, JSON.stringify({ ...kept, used: '0.0.9', seen: '0.0.9' }));
	});
	await app.see(message('updates_news_title'));
	await (await app.get('button', message('updates_news_close'))).click();
	await until(
		'the window to close',
		async () => (await app.session.find('//*[@role="dialog"]')).length === 0
	);
	await openData(app);
	await until('the backup from before the update', async () => {
		const rows = await app.session.find(`//ul[@aria-label=${JSON.stringify(message('backup_list'))}]/li`);
		const texts = await Promise.all(rows.map((row) => row.text()));
		return texts.some((text) => text.includes(message('backup_before_update', { games: '1 game' })));
	});

	await app.restart();
	await app.see(message('screen_today'));
	const kept = JSON.parse(await readFile(updates, 'utf8')) as { used: string; seen: string };
	assert.equal(kept.seen, kept.used);
	assert.notEqual(kept.seen, '0.0.9');
});
