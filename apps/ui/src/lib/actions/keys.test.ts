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
	it.each([
		{ system: 'Windows and Linux', apple: false, mod: 'ctrlKey', other: 'metaKey' },
		{ system: 'a Mac', apple: true, mod: 'metaKey', other: 'ctrlKey' }
	])('takes only the right key for Mod on $system', ({ apple, mod, other }) => {
		const fits = (key: string, modifiers: string[], shortcut: string) =>
			matches(press(key, Object.fromEntries(modifiers.map((name) => [name, true]))), shortcut, apple);
		expect(fits('k', [mod], 'Mod+K')).toBe(true);
		expect(fits('k', [other], 'Mod+K')).toBe(false);
		expect(fits('k', [], 'Mod+K')).toBe(false);
		expect(fits('k', [mod, other], 'Mod+K')).toBe(false);
		expect(fits('k', [mod, 'altKey'], 'Mod+K')).toBe(false);
		expect(fits('K', [mod, 'shiftKey'], 'Mod+K')).toBe(false);
		expect(fits('C', [mod, 'shiftKey'], 'Mod+Shift+C')).toBe(true);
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
		expect(matches(press(',', { ctrlKey: true }), 'Mod+,')).toBe(true);
	});

	it("goes by the key's place on French and Cyrillic keyboards, and by its letter on others", () => {
		expect(matches(press("'", { code: 'Digit4', ctrlKey: true }), 'Mod+4')).toBe(true);
		expect(matches(press('л', { code: 'KeyK', ctrlKey: true }), 'Mod+K')).toBe(true);
		// On a Dvorak keyboard the key of K types T.
		expect(matches(press('t', { code: 'KeyK', ctrlKey: true }), 'Mod+K')).toBe(false);
	});
});

it("writes a shortcut in the system's own way", () => {
	expect(keyLabels('Mod+Shift+C', true)).toEqual(['⇧', '⌘', 'C']);
	expect(keyLabels('Mod+Shift+C', false)).toEqual(['Ctrl', 'Shift', 'C']);
	expect(keyLabels('?', true)).toEqual(['?']);
	expect(ariaShortcut('Mod+Shift+C', true)).toBe('Meta+Shift+C');
	expect(ariaShortcut('Mod+Shift+C', false)).toBe('Control+Shift+C');
	expect(ariaShortcut('?')).toBe('?');
});
