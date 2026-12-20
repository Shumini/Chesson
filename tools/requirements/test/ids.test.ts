import { describe, expect, it } from 'vitest';
import { idsIn, isRequirementId } from '../src/ids.ts';

describe('isRequirementId', () => {
	it.each(['FR-IMP-01', 'NFR-PERF-12', 'FR-A11Y-03', 'NFR-I18N-02', 'UF-16'])('accepts %s', (id) => {
		expect(isRequirementId(id)).toBe(true);
	});

	it.each([
		'FR-IMP-1',
		'FR-imp-01',
		'FR-01',
		'NFR-PERF-123',
		'UF-1',
		'XFR-IMP-01',
		'FR-IMP-01 ',
		'QR-IMP-01'
	])('rejects %s', (id) => {
		expect(isRequirementId(id)).toBe(false);
	});
});

describe('idsIn', () => {
	it('finds every ID once, in order of appearance', () => {
		expect(idsIn('Implements FR-IMP-07 and NFR-REL-07; see FR-IMP-07 again and UF-02.')).toEqual([
			'FR-IMP-07',
			'NFR-REL-07',
			'UF-02'
		]);
	});

	it('ignores IDs glued to other letters or digits', () => {
		expect(idsIn('XFR-IMP-01 FR-IMP-012 FR-IMP-01x UF-123 UF-01a')).toEqual([]);
	});

	it('does not read FR- inside an NFR- ID', () => {
		expect(idsIn('NFR-PERF-01')).toEqual(['NFR-PERF-01']);
	});

	it('finds IDs joined by punctuation, as in branch names', () => {
		expect(idsIn('phase-1/FR-IMP-07-broken-games')).toEqual(['FR-IMP-07']);
	});

	it('finds IDs inside code, links and table cells', () => {
		expect(idsIn('`FR-REV-19` [NFR-A11Y-02](#x) | FR-DB-01 |')).toEqual([
			'FR-REV-19',
			'NFR-A11Y-02',
			'FR-DB-01'
		]);
	});
});
