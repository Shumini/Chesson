import { describe, expect, it } from 'vitest';
import { parseRegistry } from '../src/registry.ts';
import { buildReport, traces } from '../src/report.ts';
import type { Spec, TaggedTest } from '../src/trace.ts';

const registry = parseRegistry(
	[
		'| ID | Requirement | Pri | Ph | Ver |',
		'| --- | --- | --- | --- | --- |',
		'| FR-IMP-01 | Import games. | M | 1 | T |',
		'| FR-IMP-02 | Import a \\| b. | M | 0 | T |',
		'| FR-IMP-03 | Demo only. | M | 0 | D |',
		'| FR-IMP-04 | Nice to have. | S | 0 | T |',
		'| FR-IMP-05 | Later. | M | 2 | T |',
		'| FR-IMP-06 | Withdrawn: merged into FR-IMP-01. | M | 0 | T |'
	].join('\n')
);
const tests: TaggedTest[] = [{ ids: ['FR-IMP-01'], name: 'imports | all', file: 'a.rs', line: 3 }];
const specs: Spec[] = [{ file: 'docs/specs/import.md', ids: ['FR-IMP-01', 'FR-IMP-04'], problems: [] }];

describe('traces', () => {
	it('joins each requirement with its tests and specs', () => {
		const byId = new Map(traces(registry, tests, specs).map((t) => [t.requirement.id, t]));
		expect(byId.get('FR-IMP-01')?.tests).toEqual(tests);
		expect(byId.get('FR-IMP-01')?.specs).toEqual(['docs/specs/import.md']);
		expect(byId.get('FR-IMP-02')?.tests).toEqual([]);
	});
});

describe('buildReport', () => {
	const all = traces(registry, tests, specs);

	it('lists Must test-verified requirements up to the phase that have no tagged test', () => {
		expect(buildReport(all, 0).gaps.map((r) => r.id)).toEqual(['FR-IMP-02']);
		expect(buildReport(all, 1).gaps.map((r) => r.id)).toEqual(['FR-IMP-02']);
		expect(buildReport(all, 2).gaps.map((r) => r.id)).toEqual(['FR-IMP-02', 'FR-IMP-05']);
	});

	it('counts Must requirements per phase, leaving out withdrawn ones', () => {
		const { markdown } = buildReport(all, 1);
		expect(markdown).toContain('| 0 | 2 | 1 | 0 |');
		expect(markdown).toContain('| 1 | 1 | 1 | 1 |');
		expect(markdown).toContain('| 2 | 1 | 1 | 0 |');
	});

	it('names the tests and specs of each covered requirement and escapes pipes', () => {
		const { markdown } = buildReport(all, 1);
		expect(markdown).toContain(
			'| FR-IMP-01 | M | 1 | T | docs/specs/import.md | `imports \\| all` (a.rs:3) |'
		);
		expect(markdown).toContain('| FR-IMP-04 | S | 0 | T | docs/specs/import.md |  |');
		expect(markdown).toContain('| FR-IMP-02 | 0 | Import a \\| b. |');
	});

	it('says so when nothing is covered and nothing is missing', () => {
		const { markdown, gaps } = buildReport(traces(parseRegistry(''), [], []), 4);
		expect(gaps).toEqual([]);
		expect(markdown).toContain('None yet.');
		expect(markdown).toContain('None.');
	});
});
