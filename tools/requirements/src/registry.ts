import { isRequirementId } from './ids.ts';

export type Kind = 'functional' | 'non-functional' | 'user flow';
export type Priority = 'M' | 'S' | 'C' | 'W';

/** One requirement as the baseline document defines it. */
export interface Requirement {
	id: string;
	kind: Kind;
	/** The `###` heading the requirement sits under, such as `4.2 IMP: game import`. */
	section: string;
	/** The statement, or the flow's title for a user flow. */
	statement: string;
	priority?: Priority;
	/** 0 to 4; absent for user flows. */
	phase?: number;
	/** Verification methods: T test, D demonstration, I inspection, A analysis. */
	verify: string[];
	withdrawn: boolean;
	/** 1-based line in the document. */
	line: number;
}

export interface Registry {
	requirements: Map<string, Requirement>;
	/** Problems in the document itself: duplicate IDs, unknown priorities or phases, wrong area counts. */
	problems: string[];
}

const PRIORITIES = new Set(['M', 'S', 'C', 'W']);
const VERIFY = new Set(['T', 'D', 'I', 'A']);

/** Splits a Markdown table row into trimmed cells, keeping escaped pipes (`\|`) inside cells. */
export function cells(line: string): string[] {
	const inner = line.trim().replace(/^\|/, '').replace(/\|$/, '');
	return inner.split(/(?<!\\)\|/).map((cell) => cell.trim().replaceAll('\\|', '|'));
}

const isRow = (line: string) => line.trimStart().startsWith('|');
const isDivider = (line: string) => /^\|\s*:?-{3,}/.test(line.trim());

/**
 * Reads the requirements baseline: every table whose first column is `ID` defines requirements, and every
 * `### UF-nn Title` heading defines a user flow. Also checks the document against itself: each area's row
 * count must match the counts in the area tables of sections 4 and 5.
 */
export function parseRegistry(markdown: string): Registry {
	const lines = markdown.split('\n');
	const requirements = new Map<string, Requirement>();
	const problems: string[] = [];
	const declaredCounts = new Map<string, number>();
	let section = '';
	let header: string[] | undefined;
	let headerIsAreaTable = false;

	const add = (req: Requirement) => {
		const existing = requirements.get(req.id);
		if (existing) problems.push(`${req.id} is defined twice (lines ${existing.line} and ${req.line})`);
		else requirements.set(req.id, req);
	};

	lines.forEach((line, index) => {
		const lineNo = index + 1;
		const heading = /^(#{2,4})\s+(.*)$/.exec(line);
		if (heading) {
			section = heading[2]!.trim();
			header = undefined;
			// A flow's own section; the index table in section 7 usually defines it first.
			const flow = /^(UF-\d{2})\s+(.*)$/.exec(section);
			if (flow && heading[1] === '###' && !requirements.has(flow[1]!)) {
				add({
					id: flow[1]!,
					kind: 'user flow',
					section,
					statement: flow[2]!,
					verify: [],
					withdrawn: false,
					line: lineNo
				});
			}
			return;
		}
		if (!isRow(line)) {
			header = undefined;
			return;
		}
		if (isDivider(line)) return;
		const row = cells(line);
		if (!header) {
			header = row.map((c) => c.toLowerCase());
			headerIsAreaTable = header[0] === 'code' && header.some((h) => h === 'requirements' || h === 'count');
			return;
		}
		if (headerIsAreaTable) {
			const count = Number(row[row.length - 1]);
			if (row[0] && Number.isInteger(count)) declaredCounts.set(row[0], count);
			return;
		}
		if (header[0] !== 'id' || !isRequirementId(row[0] ?? '')) return;

		const col = (name: string) => {
			const i = header!.indexOf(name);
			return i >= 0 ? (row[i] ?? '') : '';
		};
		const id = row[0]!;
		if (id.startsWith('UF-')) {
			const phase = col('phase');
			add({
				id,
				kind: 'user flow',
				section,
				statement: col('flow'),
				...(/^[0-4]$/.test(phase) ? { phase: Number(phase) } : {}),
				verify: [],
				withdrawn: false,
				line: lineNo
			});
			return;
		}
		const statement = col('requirement');
		const priority = col('pri');
		const phase = col('ph');
		const verify = col('ver')
			.split(/[\s,/+]+/)
			.filter(Boolean);
		if (!PRIORITIES.has(priority))
			problems.push(`${id} (line ${lineNo}) has an unknown priority "${priority}"`);
		if (!/^[0-4]$/.test(phase)) problems.push(`${id} (line ${lineNo}) has an unknown phase "${phase}"`);
		for (const v of verify) {
			if (!VERIFY.has(v)) problems.push(`${id} (line ${lineNo}) has an unknown verification method "${v}"`);
		}
		add({
			id,
			kind: id.startsWith('NFR-') ? 'non-functional' : 'functional',
			section,
			statement,
			...(PRIORITIES.has(priority) ? { priority: priority as Priority } : {}),
			...(/^[0-4]$/.test(phase) ? { phase: Number(phase) } : {}),
			verify,
			withdrawn: /^withdrawn\b/i.test(statement),
			line: lineNo
		});
	});

	for (const [area, expected] of declaredCounts) {
		const prefix = new RegExp(`^N?FR-${area}-\\d{2}$`);
		const actual = [...requirements.keys()].filter((id) => prefix.test(id)).length;
		if (actual !== expected)
			problems.push(`area ${area} declares ${expected} requirements but defines ${actual}`);
	}
	return { requirements, problems };
}
