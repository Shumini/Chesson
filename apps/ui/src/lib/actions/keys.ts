/**
 * Keyboard shortcuts as text, such as `Mod+Shift+C`, `F` or `?`. `Mod` is Cmd on Apple computers, where Ctrl belongs to
 * the system and to text fields, and Ctrl elsewhere.
 */

import { m } from '#lib/paraglide/messages.js';

type KeyPress = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>;

function parse(shortcut: string) {
	const modifiers = shortcut.split('+');
	const key = modifiers.pop()!;
	return { key, mod: modifiers.includes('Mod'), shift: modifiers.includes('Shift') };
}

/** Whether the app runs on a computer, phone or tablet of Apple's. */
export const isApple = () => /Mac|iPhone|iPad/.test(navigator.userAgent);

/** Whether this key press is the shortcut. */
export function matches(event: KeyPress, shortcut: string, apple = isApple()): boolean {
	const { key, mod, shift } = parse(shortcut);
	const [ours, others] = apple ? [event.metaKey, event.ctrlKey] : [event.ctrlKey, event.metaKey];
	if (event.altKey || others || ours !== mod) return false;
	// Which signs need Shift differs between keyboards.
	const sign = !/^[a-z0-9]$/i.test(key);
	if (sign) return event.key === key;
	if (event.shiftKey !== shift) return false;
	if (event.key.toUpperCase() === key) return true;
	// The key's place counts where it types something else: the number row of a French keyboard, or Cyrillic letters.
	if (/^[a-z0-9]$/i.test(event.key)) return false;
	return event.code === (/\d/.test(key) ? `Digit${key}` : `Key${key}`);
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
	const names: Record<string, string> = { ...SIGNS, Home: m.key_home(), End: m.key_end() };
	return [...modifiers.filter((name) => name !== false), names[key] ?? key];
}

/** The shortcut for `aria-keyshortcuts`. */
export function ariaShortcut(shortcut: string, apple = isApple()): string {
	return shortcut.replace('Mod', apple ? 'Meta' : 'Control');
}
