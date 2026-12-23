import { describe, expect, it } from 'vitest';
import {
	directCrates,
	directNpm,
	laterMajors,
	lowest,
	major,
	verdict,
	type Checked
} from '../src/dependency-health.ts';

const NOW = new Date('2026-12-22T00:00:00Z');
const daysAgo = (days: number) => new Date(NOW.getTime() - days * 86_400_000);
const issue = 'https://github.com/Shumini/Chesson/issues/11';

/** A crate at 1.0.0 whose later major versions came out so many days ago. */
function behind(...days: number[]): Checked {
	return {
		registry: 'crates.io',
		name: 'old',
		version: '1.0.0',
		manifests: ['chesson-core'],
		later: days.map((d, i) => ({ version: `${i + 2}.0.0`, published: daysAgo(d) }))
	};
}

describe('versions', () => {
	it('takes the minor version for the major one before 1.0', () => {
		expect(['1.2.3', '12.0.0', '0.44.1', '0.0.16', '2.0.0-rc.30'].map(major)).toEqual([
			'1',
			'12',
			'0.44',
			'0.0',
			'2'
		]);
	});

	it('reads the lowest version a requirement allows', () => {
		expect(['^0.30.3', '1', '=2.0.0-rc.29', '~1.2', '>=24', '10.5.0'].map(lowest)).toEqual([
			'0.30.3',
			'1.0.0',
			'2.0.0',
			'1.2.0',
			'24.0.0',
			'10.5.0'
		]);
		expect(() => lowest('latest')).toThrow('latest');
	});

	it('lists the first release of each later major version, without prereleases', () => {
		const available = [
			'0.9.0',
			'0.10.1',
			'0.10.0',
			'1.0.0-rc.1',
			'1.0.0',
			'1.2.0',
			'0.9.5',
			'3.0.0-beta',
			'2.0.1'
		];
		expect(laterMajors('0.9.0', available)).toEqual(['0.10.0', '1.0.0', '2.0.1']);
		expect(laterMajors('2.0.0', available)).toEqual([]);
	});
});

describe('direct dependencies', () => {
	it('come from the crates, once per major version', () => {
		const crate = (name: string, req: string, source: string | null = 'registry') => ({ name, req, source });
		const direct = directCrates({
			packages: [
				{ name: 'a', dependencies: [crate('serde', '^1.0.1'), crate('b', '*', null)] },
				{ name: 'b', dependencies: [crate('serde', '^1.0.1'), crate('serde', '^0.9')] }
			]
		});
		expect(direct).toEqual([
			{ registry: 'crates.io', name: 'serde', version: '1.0.1', manifests: ['a', 'b'] },
			{ registry: 'crates.io', name: 'serde', version: '0.9.0', manifests: ['b'] }
		]);
	});

	it('come from every package.json', () => {
		const text = JSON.stringify({
			dependencies: { svelte: '^5', '@chesson/x': 'workspace:*' },
			devDependencies: { vitest: '^5' }
		});
		expect(directNpm([{ path: 'package.json', text }]).map((d) => `${d.name} ${d.version}`)).toEqual([
			'svelte 5.0.0',
			'vitest 5.0.0'
		]);
	});
});

// Verifies: NFR-MNT-07
describe('verdict', () => {
	it('allows one major version behind for any time, and two for 90 days', () => {
		expect(verdict([behind(1000), behind(1000, 90), behind()], [], NOW).problems).toEqual([]);
	});

	it('fails two behind for more than 90 days, counted from the second release', () => {
		expect(verdict([behind(1000, 91, 5)], [], NOW).problems).toEqual([
			'crates.io old is at 1 (chesson-core), 3 major versions behind; 3.0.0 made it two behind 91 days ago'
		]);
	});

	it('accepts an exception that names an issue', () => {
		const excused = { registry: 'crates.io', name: 'old', reason: 'Because.', issue };
		expect(verdict([behind(200, 91)], [excused], NOW)).toEqual({
			problems: [],
			excused: [`crates.io old 1: Because. ${issue}`]
		});
		const noIssue = verdict([behind(200, 91)], [{ ...excused, issue: 'later' }], NOW);
		expect(noIssue.problems).toEqual(['the exception for old names no issue of this repository']);
	});

	it('fails an exception that nothing needs any more', () => {
		const stale = { registry: 'crates.io', name: 'old', reason: 'Because.', issue };
		expect(verdict([behind(5)], [stale], NOW).problems).toEqual([
			'the exception for old is no longer needed; remove it'
		]);
	});
});
