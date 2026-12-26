// Looks at the menu bar of the running Mac app, as a screen reader does, and chooses an item (FR-APP-17).
import { execFileSync } from 'node:child_process';

/** Texts of the app, by their keys. */
export type Texts = Readonly<Record<string, string>>;

const quoted = (text: string) => JSON.stringify(text);

/**
 * Fails unless the menu bar has the items that macOS users look for, with their keys, and then opens the help from it.
 * `pid` is the number of the app's process.
 */
export function tryMenuBar(pid: number, app: string, texts: Texts): void {
	const item = (name: string, menu: string) =>
		`menu item ${quoted(name)} of menu ${quoted(menu)} of menu bar item ${quoted(menu)} of menu bar 1`;
	const expected: [name: string, menu: string, key: string][] = [
		[`${texts.screen_settings}…`, app, ','],
		[`${texts.action_import_games}…`, texts.menu_file!, 'O']
	];
	const lines = [
		'tell application "System Events"',
		`tell (first process whose unix id is ${pid})`,
		'set allNames to name of every menu item of every menu of every menu bar item of menu bar 1',
		...expected.map(
			([name, menu, key]) =>
				`if value of attribute "AXMenuItemCmdChar" of ${item(name, menu)} is not ${quoted(key)} then error ${quoted(`${name} has other keys`)}`
		),
		`click ${item(`${texts.action_show_help} (F1)`, texts.help_title!)}`,
		'return allNames',
		'end tell',
		'end tell'
	];
	const names = execFileSync('osascript', ['-s', 's', ...lines.flatMap((line) => ['-e', line])], {
		encoding: 'utf8'
	});
	console.log(`The menu bar: ${names}`);
}
