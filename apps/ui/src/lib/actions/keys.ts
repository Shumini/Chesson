/**
 * Keyboard shortcuts as text, such as `Mod+Shift+C`, `F` or `?`. `Mod` is Cmd on Apple computers, where Ctrl belongs to
 * the system and to text fields, and Ctrl elsewhere.
 */

import { m } from '#lib/paraglide/messages.js';

type KeyPress = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>;

function parse(shortcut: string) {
	// The key itself can be a plus sign.
	const [, mod, shift, key] = /^(Mod\+)?(Shift\+)?(.+)$/.exec(shortcut)!;
	return { key: key!, mod: mod !== undefined, shift: shift !== undefined };
}

/** A letter or digit of any alphabet, unlike a sign. */
const isLetterOrDigit = (key: string) => /^[\p{Letter}\p{Number}]$/u.test(key);

/** The name of a key in a shortcut. A letter is a capital, unless that takes two letters, as for the German ß. */
function nameOf({ key }: KeyPress): string {
	const capital = key.toUpperCase();
	return capital.length === 1 ? capital : key;
}

/**
 * The letter or digit that an English keyboard has at the key's place, where that says more than what the key types: for
 * letters of other alphabets, and with Ctrl or Cmd for the number row, which has signs on a French keyboard.
 */
function placeOf({ key, code, ctrlKey, metaKey }: KeyPress): string | undefined {
	if (/^[a-z0-9]$/i.test(key)) return undefined;
	const [, kind, place] = /^(Digit|Key)(\w)$/.exec(code) ?? [];
	return (kind === 'Digit' ? ctrlKey || metaKey : isLetterOrDigit(key)) ? place : undefined;
}

/**
 * Where a shortcut works. `outsideText`: not where text is typed, which has its own use for the key. `board`: only while
 * the board has the focus, or something beside it with `data-board-keys`, because a single letter is easily pressed or
 * spoken by accident (WCAG 2.1.4).
 */
export type Where = 'everywhere' | 'outsideText' | 'board';

export function whereOf(shortcut: string): Where {
	const { key, mod } = parse(shortcut);
	// Text fields take back what was typed, and move the cursor.
	if (mod) return /^([ZY]|Arrow.+|Home|End|Page.+)$/.test(key) ? 'outsideText' : 'everywhere';
	return isLetterOrDigit(key) ? 'board' : 'outsideText';
}

/** Whether the app runs on a computer, phone or tablet of Apple's. */
export const isApple = () => /Mac|iPhone|iPad/.test(navigator.userAgent);

/** Whether the app runs on a Mac. iPads call themselves one too, but have a touch screen. */
export const isMac = () => /Mac/.test(navigator.userAgent) && navigator.maxTouchPoints === 0;

/** Whether this key press is the shortcut. */
export function matches(event: KeyPress, shortcut: string, apple = isApple()): boolean {
	const { key, mod, shift } = parse(shortcut);
	const [ours, others] = apple ? [event.metaKey, event.ctrlKey] : [event.ctrlKey, event.metaKey];
	if (event.altKey || others || ours !== mod) return false;
	// Which signs need Shift differs between keyboards.
	const isSign = key.length === 1 && !isLetterOrDigit(key);
	if (isSign) return event.key === key;
	return event.shiftKey === shift && (nameOf(event) === key || placeOf(event) === key);
}

/** Keys with a name that can be a shortcut. The others, such as Enter and Tab, work the controls themselves. */
const NAMED = /^(Arrow(Left|Right|Up|Down)|Home|End|PageUp|PageDown|F([1-9]|1[0-2]))$/;

/** Selecting, copying, cutting and pasting in text fields, and quitting, closing and hiding on a Mac. */
const TAKEN_BY_SYSTEM = /^Mod\+[ACXVQWHM]$/;

/** Why a key press can't be a shortcut. */
export type Unusable = 'modifier' | 'key' | 'system';

/**
 * The shortcut that a player pressed, for whom it is to become one. `null` as long as only Ctrl or the like is down.
 */
export function shortcutOf(
	event: KeyPress,
	apple = isApple()
): { shortcut: string } | { unusable: Unusable } | null {
	const { key, shiftKey } = event;
	if (/^(Shift|Control|Alt|AltGraph|Meta|CapsLock|Fn|Dead|Process|Unidentified)$/.test(key)) return null;
	const [mod, other] = apple ? [event.metaKey, event.ctrlKey] : [event.ctrlKey, event.metaKey];
	if (other || event.altKey) return { unusable: 'modifier' };

	const name = placeOf(event) ?? nameOf(event);
	if (name.length > 1 ? !NAMED.test(name) : name.trim() === '') return { unusable: 'key' };

	const isSign = name.length === 1 && !isLetterOrDigit(name);
	const modifiers = [mod && 'Mod', shiftKey && !isSign && 'Shift'].filter((modifier) => modifier !== false);
	const shortcut = [...modifiers, name].join('+');
	return TAKEN_BY_SYSTEM.test(shortcut) ? { unusable: 'system' } : { shortcut };
}

/** Whether the text is a shortcut as `shortcutOf` writes them. */
export function isShortcut(text: string): boolean {
	const { key } = parse(text || ' ');
	const isCharacter = key.length === 1 && key.trim() !== '' && !/[a-z]/.test(key);
	return (NAMED.test(key) || isCharacter) && !TAKEN_BY_SYSTEM.test(text);
}

/** Keys whose names are signs. */
const SIGNS: Readonly<Record<string, string>> = {
	ArrowLeft: '←',
	ArrowRight: '→',
	ArrowUp: '↑',
	ArrowDown: '↓'
};

/** The keys of a shortcut, as they are written on the keyboard and in the order of the system's own menus. */
export function keyLabels(shortcut: string, apple = isApple()): string[] {
	const { key, mod, shift } = parse(shortcut);
	const modifiers = apple ? [shift && '⇧', mod && '⌘'] : [mod && m.key_ctrl(), shift && m.key_shift()];
	const names: Record<string, string> = {
		...SIGNS,
		Home: m.key_home(),
		End: m.key_end(),
		PageUp: m.key_page_up(),
		PageDown: m.key_page_down()
	};
	return [...modifiers.filter((name) => name !== false), names[key] ?? key];
}

/** The shortcut for `aria-keyshortcuts`. */
export function ariaShortcut(shortcut: string, apple = isApple()): string {
	return shortcut.replace(/^Mod/, apple ? 'Meta' : 'Control');
}
