import { describe, expect, it } from 'vitest';
import { arrowsOf } from './arrows.ts';
import { formatPosition, formatScore, formatSpeed, shortScore } from './score.ts';

// Verifies: FR-ANA-01
describe('evaluations', () => {
	it.each([
		['cp', 34, '+0.34', '0.3'],
		['cp', -7, '-0.07', '0.1'],
		['cp', 0, '0.00', '0.0'],
		['cp', 994, '+9.94', '9.9'],
		['cp', -1240, '-12.40', '12'],
		['mate', 3, '+M3', 'M3'],
		['mate', -1, '-M1', 'M1']
	] as const)('writes %s %i as %s, and as %s in the bar', (kind, value, long, short) => {
		expect(formatScore({ kind, value })).toBe(long);
		expect(shortScore({ kind, value })).toBe(short);
	});

	it.each([
		['mate', 0, 100, '1–0'],
		['mate', 0, 0, '0–1'],
		['mate', -2, 0, '-M2'],
		['cp', 0, 50, '0.00']
	] as const)('writes %s %i where White has %i%% as %s', (kind, value, whitePercent, text) => {
		expect(formatPosition({ score: { kind, value }, whitePercent })).toBe(text);
	});

	it('shortens the speed', () => {
		expect(formatSpeed(1_240_000)).toBe('1.24M');
	});
});

// Verifies: FR-ANA-06
describe('arrows', () => {
	const lines = ['e7e8q', 'e7e8n', 'g1f3'].map((first) => ({ first }));

	it('draws the first move of each line once, the best one on top of the others', () => {
		expect(arrowsOf(lines, false)).toEqual([
			{ orig: 'g1', dest: 'f3', brush: 'other' },
			{ orig: 'e7', dest: 'e8', brush: 'best' }
		]);
	});

	it('draws threats in their own colour', () => {
		expect(arrowsOf(lines, true).map(({ brush }) => brush)).toEqual(['other', 'threat']);
	});
});
