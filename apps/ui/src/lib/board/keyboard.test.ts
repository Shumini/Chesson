import { describe, expect, it } from 'vitest';
import { navigateSquare, pageShortcut, toRows } from '#lib/board/keyboard.ts';
import { orderedSquares } from '#lib/chess/fen.ts';

// Verifies: NFR-A11Y-02
describe('navigateSquare', () => {
	it('moves with the arrows in screen space for white', () => {
		expect(navigateSquare('e4', { key: 'ArrowUp' }, 'w')).toBe('e5');
		expect(navigateSquare('e4', { key: 'ArrowDown' }, 'w')).toBe('e3');
		expect(navigateSquare('e4', { key: 'ArrowLeft' }, 'w')).toBe('d4');
		expect(navigateSquare('e4', { key: 'ArrowRight' }, 'w')).toBe('f4');
	});

	it('mirrors directions when the board is flipped', () => {
		expect(navigateSquare('e4', { key: 'ArrowUp' }, 'b')).toBe('e3');
		expect(navigateSquare('e4', { key: 'ArrowLeft' }, 'b')).toBe('f4');
	});

	it('stops at the edge of the board', () => {
		expect(navigateSquare('a8', { key: 'ArrowUp' }, 'w')).toBe('a8');
		expect(navigateSquare('a8', { key: 'ArrowLeft' }, 'w')).toBe('a8');
		expect(navigateSquare('h1', { key: 'ArrowUp' }, 'b')).toBe('h1');
	});

	it('jumps to the ends of the row with Home and End', () => {
		expect(navigateSquare('e4', { key: 'Home' }, 'w')).toBe('a4');
		expect(navigateSquare('e4', { key: 'End' }, 'w')).toBe('h4');
		expect(navigateSquare('e4', { key: 'Home' }, 'b')).toBe('h4');
	});

	it('jumps to the corners with Ctrl or Cmd', () => {
		expect(navigateSquare('e4', { key: 'Home', ctrlKey: true }, 'w')).toBe('a8');
		expect(navigateSquare('e4', { key: 'End', metaKey: true }, 'w')).toBe('h1');
		expect(navigateSquare('e4', { key: 'Home', ctrlKey: true }, 'b')).toBe('h1');
	});

	it('ignores keys that do not navigate', () => {
		expect(navigateSquare('e4', { key: 'Enter' }, 'w')).toBeNull();
		expect(navigateSquare('e4', { key: 'f' }, 'w')).toBeNull();
	});
});

describe('toRows', () => {
	it('splits the board into eight rows in display order', () => {
		const rows = toRows(orderedSquares('w'));
		expect(rows).toHaveLength(8);
		expect(rows.every((row) => row.length === 8)).toBe(true);
		expect(rows[0]?.[0]).toBe('a8');
		expect(rows[7]?.[7]).toBe('h1');
		expect(toRows(orderedSquares('b'))[0]?.[0]).toBe('h1');
	});
});

// Verifies: NFR-A11Y-02
describe('pageShortcut', () => {
	const key = (k: string, mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean }> = {}) => ({
		key: k,
		ctrlKey: false,
		metaKey: false,
		altKey: false,
		...mods
	});
	const onBoard = { inTextField: false, onBoard: true };
	const elsewhere = { inTextField: false, onBoard: false };
	const inField = { inTextField: true, onBoard: false };

	it('flips with F only while the board has focus (WCAG 2.1.4)', () => {
		expect(pageShortcut(key('f'), onBoard)).toBe('flip');
		expect(pageShortcut(key('F'), onBoard)).toBe('flip');
		expect(pageShortcut(key('f'), elsewhere)).toBeUndefined();
		expect(pageShortcut(key('f'), inField)).toBeUndefined();
	});

	it('leaves F with a modifier to the browser and the OS', () => {
		expect(pageShortcut(key('f', { ctrlKey: true }), onBoard)).toBeUndefined();
		expect(pageShortcut(key('f', { metaKey: true }), onBoard)).toBeUndefined();
		expect(pageShortcut(key('f', { altKey: true }), onBoard)).toBeUndefined();
	});

	it('undoes with Ctrl+Z or Cmd+Z anywhere outside a text field', () => {
		expect(pageShortcut(key('z', { ctrlKey: true }), elsewhere)).toBe('undo');
		expect(pageShortcut(key('z', { metaKey: true }), onBoard)).toBe('undo');
		expect(pageShortcut(key('z', { ctrlKey: true }), inField)).toBeUndefined();
		expect(pageShortcut(key('z'), onBoard)).toBeUndefined();
	});
});
