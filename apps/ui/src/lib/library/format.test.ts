import { describe, expect, it } from 'vitest';
import { formatDate, formatPlayers, formatSource, formatTimeControl } from './format.ts';

describe('games list values', () => {
	it.each([
		['180+2', '3+2'],
		['600', '10+0'],
		['30', '½+0'],
		['90+1', '90s+1'],
		['1/86400', '1 day'],
		['1/259200', '3 days'],
		['40/7200:3600', ''],
		['-', '']
	])('writes the time control %s as "%s"', (tag, text) => {
		expect(formatTimeControl(tag)).toBe(text);
	});

	it('writes dates, and leaves days that do not exist alone', () => {
		expect(formatDate('2026-12-01')).toBe('1 Dec 2026');
		expect(formatDate('1899-02-31')).toBe('1899-02-31');
	});

	// Verifies: FR-ANA-08
	it('names the players, and what was saved without any', () => {
		const names = { white: 'Ann', black: '?', source: 'pgn' };
		expect(formatPlayers(names)).toBe('Ann – Unknown');
		expect(formatPlayers({ ...names, source: 'analysis' })).toBe('Ann – Unknown');
		expect(formatPlayers({ ...names, white: '?' })).toBe('Unknown – Unknown');
		expect(formatPlayers({ white: '?', black: '?', source: 'analysis' })).toBe('Saved analysis');
	});

	it('names the sources', () => {
		expect(formatSource('pgn')).toBe('PGN');
		expect(formatSource('other')).toBe('other');
	});
});
