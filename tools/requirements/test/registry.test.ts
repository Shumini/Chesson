import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { cells, parseRegistry } from '../src/registry.ts';

const doc = (body: string) => body.trim().replaceAll(/^\t+/gm, '');

const SAMPLE = doc(`
	## 4. Functional requirements

	| Code | Area | Requirements |
	| --- | --- | --- |
	| IMP | Game import | 2 |
	| A11Y | Accessibility | 1 |

	### 4.1 IMP: game import

	| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
	| --- | --- | --- | --- | --- | --- | --- |
	| FR-IMP-01 | Import every game. | M | 1 | T | All 1,000 games stored. | P-02 |
	| FR-IMP-02 | Withdrawn: replaced by FR-IMP-01. | S | 2 | T, D | None. | P-02 |

	### 4.2 A11Y: accessibility

	| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
	| --- | --- | --- | --- | --- | --- | --- |
	| FR-A11Y-01 | Board is playable by keyboard, a \\| b. | M | 0 | T | E2E. | UF-01 |

	## 5. Non-functional requirements

	| Code | Quality | Count |
	| --- | --- | --- |
	| PERF | Performance | 1 |

	| ID | Requirement | Target and how measured | Pri | Ph | Ver |
	| --- | --- | --- | --- | --- | --- |
	| NFR-PERF-01 | Cold start. | Under 1 s. | M | 1 | A |

	## 7. User flows

	| ID | Flow | Persona | Phase | Gate flow |
	| --- | --- | --- | --- | --- |
	| UF-01 | First run | P-01 | 1 | Yes |

	### UF-01 First run

	Steps.

	### UF-02 Daily plan

	Steps.
`);

describe('cells', () => {
	it('splits a row and keeps escaped pipes in their cell', () => {
		expect(cells('| a | b \\| c |  d  |')).toEqual(['a', 'b | c', 'd']);
	});
});

describe('parseRegistry', () => {
	const { requirements, problems } = parseRegistry(SAMPLE);

	it('reads functional, non-functional and user flow requirements', () => {
		expect(problems).toEqual([]);
		expect([...requirements.keys()]).toEqual([
			'FR-IMP-01',
			'FR-IMP-02',
			'FR-A11Y-01',
			'NFR-PERF-01',
			'UF-01',
			'UF-02'
		]);
	});

	it('maps columns by header name in both table shapes', () => {
		expect(requirements.get('FR-IMP-01')).toMatchObject({
			kind: 'functional',
			section: '4.1 IMP: game import',
			statement: 'Import every game.',
			priority: 'M',
			phase: 1,
			verify: ['T'],
			withdrawn: false
		});
		expect(requirements.get('NFR-PERF-01')).toMatchObject({
			kind: 'non-functional',
			priority: 'M',
			phase: 1,
			verify: ['A']
		});
		expect(requirements.get('FR-A11Y-01')?.statement).toBe('Board is playable by keyboard, a | b.');
	});

	it('splits several verification methods', () => {
		expect(requirements.get('FR-IMP-02')?.verify).toEqual(['T', 'D']);
	});

	it('marks a requirement whose statement starts with "Withdrawn" as withdrawn', () => {
		expect(requirements.get('FR-IMP-02')?.withdrawn).toBe(true);
	});

	it('takes user flows from the index table first and from headings otherwise', () => {
		expect(requirements.get('UF-01')).toMatchObject({ kind: 'user flow', statement: 'First run', phase: 1 });
		expect(requirements.get('UF-02')).toMatchObject({
			kind: 'user flow',
			statement: 'Daily plan',
			section: 'UF-02 Daily plan'
		});
	});

	it('reports an ID defined twice', () => {
		const result = parseRegistry(
			`${SAMPLE}\n\n| ID | Requirement | Pri | Ph | Ver |\n| --- | --- | --- | --- | --- |\n| NFR-PERF-01 | Again. | M | 1 | A |`
		);
		expect(result.problems).toContainEqual(expect.stringMatching(/^NFR-PERF-01 is defined twice/));
	});

	it('reports unknown priorities, phases and verification methods', () => {
		const result = parseRegistry(
			doc(`
				| ID | Requirement | Pri | Ph | Ver |
				| --- | --- | --- | --- | --- |
				| FR-X-01 | Something. | High | 5 | T, Q |
			`)
		);
		expect(result.problems).toEqual([
			'FR-X-01 (line 3) has an unknown priority "High"',
			'FR-X-01 (line 3) has an unknown phase "5"',
			'FR-X-01 (line 3) has an unknown verification method "Q"'
		]);
	});

	it('reports an area whose rows do not match its declared count', () => {
		const result = parseRegistry(SAMPLE.replace('| IMP | Game import | 2 |', '| IMP | Game import | 3 |'));
		expect(result.problems).toEqual(['area IMP declares 3 requirements but defines 2']);
	});

	it('ignores tables whose first column is not ID', () => {
		const result = parseRegistry('| Term | Meaning |\n| --- | --- |\n| FR-IMP-01 | Not a definition. |');
		expect(result.requirements.size).toBe(0);
	});
});

describe('the baseline in docs/requirements', () => {
	const text = readFileSync(new URL('../../../docs/requirements/requirements.md', import.meta.url), 'utf8');
	const { requirements, problems } = parseRegistry(text);
	const count = (kind: string) => [...requirements.values()].filter((r) => r.kind === kind).length;

	it('parses with no problems', () => {
		expect(problems).toEqual([]);
	});

	it('defines 174 functional and 82 non-functional requirements and 16 user flows (version 1.3)', () => {
		expect(count('functional')).toBe(174);
		expect(count('non-functional')).toBe(82);
		expect(count('user flow')).toBe(16);
	});

	it('gives every requirement a priority, a phase and a verification method', () => {
		const incomplete = [...requirements.values()].filter(
			(r) =>
				r.kind !== 'user flow' && (r.priority === undefined || r.phase === undefined || r.verify.length === 0)
		);
		expect(incomplete.map((r) => r.id)).toEqual([]);
	});
});
