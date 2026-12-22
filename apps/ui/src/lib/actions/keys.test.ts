import { describe, expect, it } from 'vitest';
import { ariaShortcut, keyLabels, matches } from './keys.ts';

const press = (key: string, modifiers: Partial<KeyboardEvent> = {}) => ({
	key,
	code: '',
	ctrlKey: false,
	metaKey: false,
	altKey: false,
	shiftKey: false,
	...modifiers
});

// Verifies: FR-APP-05
describe('matches', () => {
	it('takes Ctrl or Cmd for Mod, and no other modifier', () => {
		expect(matches(press('k', { ctrlKey: true }), 'Mod+K')).toBe(true);
		expect(matches(press('k', { metaKey: true }), 'Mod+K')).toBe(true);
		expect(matches(press('k'), 'Mod+K')).toBe(false);
		expect(matches(press('k', { ctrlKey: true, metaKey: true }), 'Mod+K')).toBe(false);
		expect(matches(press('k', { ctrlKey: true, altKey: true }), 'Mod+K')).toBe(false);
		expect(matches(press('K', { ctrlKey: true, shiftKey: true }), 'Mod+K')).toBe(false);
		expect(matches(press('C', { ctrlKey: true, shiftKey: true }), 'Mod+Shift+C')).toBe(true);
	});

	it('leaves a letter with a modifier to others, and takes it with caps lock', () => {
		expect(matches(press('f'), 'F')).toBe(true);
		expect(matches(press('F'), 'F')).toBe(true);
		expect(matches(press('f', { ctrlKey: true }), 'F')).toBe(false);
		expect(matches(press('f', { metaKey: true }), 'F')).toBe(false);
		expect(matches(press('f', { altKey: true }), 'F')).toBe(false);
	});

	it('takes a sign however the keyboard types it', () => {
		expect(matches(press('?', { shiftKey: true }), '?')).toBe(true);
		expect(matches(press('?'), '?')).toBe(true);
		expect(matches(press('/'), '?')).toBe(false);
		expect(matches(press(',', { metaKey: true }), 'Mod+,')).toBe(true);
	});

	it("goes by the key's place on French and Cyrillic keyboards, and by its letter on others", () => {
		expect(matches(press("'", { code: 'Digit4', ctrlKey: true }), 'Mod+4')).toBe(true);
		expect(matches(press('л', { code: 'KeyK', ctrlKey: true }), 'Mod+K')).toBe(true);
		// On a Dvorak keyboard the key of K types T.
		expect(matches(press('t', { code: 'KeyK', ctrlKey: true }), 'Mod+K')).toBe(false);
	});
});

it('writes a shortcut as on the keyboard', () => {
	expect(keyLabels('Mod+Shift+C', true)).toEqual(['⌘', '⇧', 'C']);
	expect(keyLabels('Mod+Shift+C', false)).toEqual(['Ctrl', 'Shift', 'C']);
	expect(ariaShortcut('Mod+Shift+C')).toBe('Control+Shift+C Meta+Shift+C');
	expect(ariaShortcut('?')).toBe('?');
});
