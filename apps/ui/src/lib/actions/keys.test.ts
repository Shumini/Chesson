import { describe, expect, it } from 'vitest';
import { ariaShortcut, isShortcut, keyLabels, matches, shortcutOf, whereOf } from './keys.ts';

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
		// The comma of a French keyboard is at the place of M.
		expect(matches(press(',', { code: 'KeyM', ctrlKey: true }), 'Mod+M')).toBe(false);
	});

	it('takes a letter that only some keyboards have, also with caps lock', () => {
		expect(matches(press('ö', { code: 'Semicolon' }), 'Ö')).toBe(true);
		expect(matches(press('Ö', { code: 'Semicolon' }), 'Ö')).toBe(true);
		expect(matches(press('Ö', { code: 'Semicolon', shiftKey: true }), 'Ö')).toBe(false);
	});
});

// Verifies: FR-APP-05
describe('shortcutOf', () => {
	const ctrl = { ctrlKey: true };
	const shift = { shiftKey: true };
	it.each([
		['f', { code: 'KeyF' }, 'F'],
		['F', { ...shift, code: 'KeyF' }, 'Shift+F'],
		['j', { ...ctrl, code: 'KeyJ' }, 'Mod+J'],
		['J', { ...ctrl, ...shift, code: 'KeyJ' }, 'Mod+Shift+J'],
		['?', { ...shift, code: 'Slash' }, '?'],
		['+', { ...ctrl, ...shift, code: 'Equal' }, 'Mod++'],
		['ArrowLeft', { ...ctrl, code: 'ArrowLeft' }, 'Mod+ArrowLeft'],
		['F2', { ...shift, code: 'F2' }, 'Shift+F2'],
		// The number row of a French keyboard, and one with Cyrillic letters.
		["'", { ...ctrl, code: 'Digit4' }, 'Mod+4'],
		['а', { code: 'KeyF' }, 'F'],
		['л', { ...ctrl, code: 'KeyK' }, 'Mod+K'],
		// Signs at the places of letters, on a French and a Dvorak keyboard.
		[',', { ...ctrl, code: 'KeyM' }, 'Mod+,'],
		['.', { ...ctrl, code: 'KeyE' }, 'Mod+.'],
		// Letters that an English keyboard has no place for.
		['ö', { code: 'Semicolon' }, 'Ö'],
		['Ö', { ...shift, code: 'Semicolon' }, 'Shift+Ö'],
		['ß', { code: 'Minus' }, 'ß'],
		['é', { code: 'Digit2' }, 'É']
	])('reads %j with %o as %s, which the same keys then match', (key, more, shortcut) => {
		const event = press(key, more);
		expect(shortcutOf(event, false)).toEqual({ shortcut });
		expect(isShortcut(shortcut)).toBe(true);
		expect(matches(event, shortcut, false)).toBe(true);
	});

	it.each([
		['Control', ctrl, null],
		['Dead', {}, null],
		['Enter', {}, { unusable: 'key' }],
		[' ', {}, { unusable: 'key' }],
		['Delete', {}, { unusable: 'key' }],
		['f', { altKey: true }, { unusable: 'modifier' }],
		['f', { metaKey: true }, { unusable: 'modifier' }],
		['c', ctrl, { unusable: 'system' }],
		['q', ctrl, { unusable: 'system' }]
	])('takes no %j with %o', (key, more, answer) => {
		expect(shortcutOf(press(key, more), false)).toEqual(answer);
	});

	it('has Cmd on a Mac, where Ctrl belongs to the system', () => {
		expect(shortcutOf(press('j', { metaKey: true }), true)).toEqual({ shortcut: 'Mod+J' });
		expect(shortcutOf(press('j', ctrl), true)).toEqual({ unusable: 'modifier' });
	});
});

it.each(['', 'Enter', 'Mod+Enter', 'f', 'Alt+F', 'Mod+C', 'Mod+', ' '])('is no shortcut: %j', (text) => {
	expect(isShortcut(text)).toBe(false);
});

// Verifies: FR-APP-05, NFR-A11Y-02
it('keeps keys away from where they mean something else', () => {
	expect(['F', '7', 'Shift+F', 'Ö', 'ß', 'Х'].map(whereOf)).toEqual(Array(6).fill('board'));
	const signsAndEditing = [
		'?',
		'ArrowLeft',
		'F2',
		'Mod+Z',
		'Mod+ArrowLeft',
		'Mod+Shift+Home',
		'Mod+PageDown'
	];
	expect(signsAndEditing.map(whereOf)).toEqual(Array(7).fill('outsideText'));
	expect(['Mod+K', 'Mod+Shift+C', 'Mod+,', 'Mod+F2'].map(whereOf)).toEqual(Array(4).fill('everywhere'));
});

it('takes a key with a name only with the right modifiers', () => {
	expect(matches(press('ArrowLeft'), 'ArrowLeft')).toBe(true);
	expect(matches(press('ArrowLeft', { shiftKey: true }), 'ArrowLeft')).toBe(false);
});

it("writes a shortcut in the system's own way", () => {
	expect(keyLabels('Mod+Shift+C', true)).toEqual(['⇧', '⌘', 'C']);
	expect(keyLabels('Mod+Shift+C', false)).toEqual(['Ctrl', 'Shift', 'C']);
	expect(keyLabels('?', true)).toEqual(['?']);
	expect(ariaShortcut('Mod+Shift+C', true)).toBe('Meta+Shift+C');
	expect(ariaShortcut('Mod+Shift+C', false)).toBe('Control+Shift+C');
	expect(ariaShortcut('?')).toBe('?');
});
