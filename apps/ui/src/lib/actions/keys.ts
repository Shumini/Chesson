/**
 * Keyboard shortcuts as text, such as `Mod+Shift+C`, `F` or `?`. `Mod` is Cmd on Apple computers and Ctrl elsewhere.
 * A press of either counts.
 */

import { m } from '#lib/paraglide/messages.js';

type KeyPress = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>;

function parse(shortcut: string) {
	const modifiers = shortcut.split('+');
	const key = modifiers.pop()!;
	return { key, mod: modifiers.includes('Mod'), shift: modifiers.includes('Shift') };
}

/** Whether this key press is the shortcut. */
export function matches(event: KeyPress, shortcut: string): boolean {
	const { key, mod, shift } = parse(shortcut);
	if (event.altKey || (event.ctrlKey && event.metaKey) || (event.ctrlKey || event.metaKey) !== mod)
		return false;
	// Which signs need Shift differs between keyboards.
	const sign = !/^[a-z0-9]$/i.test(key);
	if (sign) return event.key === key;
	if (event.shiftKey !== shift) return false;
	if (event.key.toUpperCase() === key) return true;
	// The key's place counts where it types something else: the number row of a French keyboard, or Cyrillic letters.
	if (/^[a-z0-9]$/i.test(event.key)) return false;
	return event.code === (/\d/.test(key) ? `Digit${key}` : `Key${key}`);
}

const isApple = () => /Mac|iPhone|iPad/.test(navigator.userAgent);

/** The keys of a shortcut, as they are written on the keyboard. */
export function keyLabels(shortcut: string, apple = isApple()): string[] {
	const names: Record<string, string> = apple
		? { Mod: '⌘', Shift: '⇧' }
		: { Mod: m.key_ctrl(), Shift: m.key_shift() };
	return shortcut.split('+').map((key) => names[key] ?? key);
}

/** The shortcut for `aria-keyshortcuts`. */
export function ariaShortcut(shortcut: string): string {
	return shortcut.startsWith('Mod+')
		? `${shortcut.replace('Mod', 'Control')} ${shortcut.replace('Mod', 'Meta')}`
		: shortcut;
}
