import { describe, expect, it } from 'vitest';
import type { ReportDto_Serialize as Report } from '#lib/bindings.ts';
import { games, hasProblems, reportText, summary } from './report.ts';

const report = (totals: Partial<Report['totals']>, rest: Partial<Report> = {}): Report => ({
	end: { kind: 'finished' },
	totals: { read: 0, stored: 0, continued: 0, alreadyPresent: 0, variants: 0, broken: 0, ...totals },
	broken: [],
	unreadable: [],
	...rest
});

// Verifies: UF-02
describe('import report', () => {
	it('sums up in one line', () => {
		expect(summary(report({ stored: 1240, broken: 2, variants: 1 }))).toBe('1,240 games imported, 3 skipped');
		expect(summary(report({ stored: 1 }))).toBe('1 game imported');
		expect(summary(report({ alreadyPresent: 500 }))).toBe('0 games imported, 500 already in your library');
		expect(summary(report({ stored: 1000 }, { end: { kind: 'cancelled' } }))).toBe(
			'Import cancelled. 1,000 games imported'
		);
		expect(games(1)).toBe('1 game');
	});

	it('has something to tell when anything was left out', () => {
		expect(hasProblems(report({ stored: 5, alreadyPresent: 2 }))).toBe(false);
		expect(hasProblems(report({ broken: 1 }))).toBe(true);
		expect(hasProblems(report({}, { end: { kind: 'failed', reason: 'The disk is full.' } }))).toBe(true);
		expect(hasProblems(report({}, { unreadable: [{ path: 'a', reason: 'b' }] }))).toBe(true);
	});

	it('lists every problem in the text to copy', () => {
		const text = reportText(
			report(
				{ stored: 10, broken: 3, variants: 2 },
				{
					end: { kind: 'failed', reason: 'disk full' },
					broken: [
						{ file: 'club.pgn', number: 12, line: 340, reason: 'illegal move Rxe8' },
						{ file: null, number: 2, line: 7, reason: 'comment never closes' }
					],
					unreadable: [{ path: '/games/gone.pgn', reason: 'not found' }]
				}
			)
		);
		expect(text.split('\n')).toEqual([
			'Import stopped. 10 games imported, 5 skipped',
			'Reason: disk full',
			'Chess variants skipped: 2',
			'Could not read /games/gone.pgn: not found',
			'club.pgn, game 12, line 340: illegal move Rxe8',
			'game 2, line 7: comment never closes',
			'And 1 game more that could not be read.'
		]);
	});
});
