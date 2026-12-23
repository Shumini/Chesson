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

const isAlphanumeric = (key: string) => /^[a-z0-9]$/i.test(key);

/**
 * Where a shortcut works. `outsideText`: not where text is typed, which has its own use for the key. `board`: only while
 * the board has the focus, because a single letter is easily pressed or spoken by accident (WCAG 2.1.4).
 */
export type Where = 'everywhere' | 'outsideText' | 'board';

export function whereOf(shortcut: string): Where {
	const { key, mod } = parse(shortcut);
	// Text fields take back what was typed.
	if (mod) return key === 'Z' || key === 'Y' ? 'outsideText' : 'everywhere';
	return isAlphanumeric(key) ? 'board' : 'outsideText';
}

/** Whether the app runs on a computer, phone or tablet of Apple's. */
export const isApple = () => /Mac|iPhone|iPad/.test(navigator.userAgent);

/** Whether this key press is the shortcut. */
export function matches(event: KeyPress, shortcut: string, apple = isApple()): boolean {
	const { key, mod, shift } = parse(shortcut);
	const [ours, others] = apple ? [event.metaKey, event.ctrlKey] : [event.ctrlKey, event.metaKey];
	if (event.altKey || others || ours !== mod) return false;
	// Which signs need Shift differs between keyboards.
	const isSign = key.length === 1 && !isAlphanumeric(key);
	if (isSign) return event.key === key;
	if (event.shiftKey !== shift) return false;
	if (key.length > 1) return event.key === key;
	if (event.key.toUpperCase() === key) return true;
	// The key's place counts where it types something else: the number row of a French keyboard, or Cyrillic letters.
	return !isAlphanumeric(event.key) && placeOf(event) === key;
}

/** The letter or digit that an English keyboard has at the key's place. */
const placeOf = ({ code }: KeyPress) => /^(?:Digit|Key)(\w)$/.exec(code)?.[1];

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

	let name = key.toUpperCase();
	// Goes by the key's place, as `matches` does, for Cyrillic letters and for the number row with Ctrl or Cmd.
	const isLetterOfAnother = /\p{Letter}/u.test(key) && key.length === 1;
	if (!isAlphanumeric(key) && (mod || isLetterOfAnother)) name = placeOf(event) ?? key;
	else if (!isAlphanumeric(key)) name = key;
	if (name.length > 1 ? !NAMED.test(name) : name.trim() === '') return { unusable: 'key' };

	const isSign = name.length === 1 && !isAlphanumeric(name);
	const modifiers = [mod && 'Mod', shiftKey && !isSign && 'Shift'].filter((modifier) => modifier !== false);
	const shortcut = [...modifiers, name].join('+');
	return TAKEN_BY_SYSTEM.test(shortcut) ? { unusable: 'system' } : { shortcut };
}

/** Whether the text is a shortcut as `shortcutOf` writes them. */
export function isShortcut(text: string): boolean {
	const { key } = parse(text || ' ');
	return (NAMED.test(key) || /^[^a-z\s]$/.test(key)) && !TAKEN_BY_SYSTEM.test(text);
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
