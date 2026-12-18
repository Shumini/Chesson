import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { checkPullRequest, section } from '../src/pr.ts';

const TEMPLATE = readFileSync(new URL('../../../.github/pull_request_template.md', import.meta.url), 'utf8');

describe('section', () => {
	const body = '## Summary\nx\n## Requirements\n- FR-IMP-07\n### Notes\ninner\n## Acceptance criteria\ny';

	it('returns the text under a heading, including deeper headings', () => {
		expect(section(body, 'Requirements')).toBe('- FR-IMP-07\n### Notes\ninner');
	});

	it('matches case-insensitively and returns undefined when absent', () => {
		expect(section(body, 'acceptance criteria')).toBe('y');
		expect(section(body, 'Screenshots')).toBeUndefined();
	});
});

describe('checkPullRequest', () => {
	it('accepts cited IDs with acceptance criteria', () => {
		const body =
			'## Requirements\n- FR-IMP-07 (implements)\n- NFR-REL-07 (affects)\n\n## Acceptance criteria\n- FR-IMP-07: broken games listed';
		expect(checkPullRequest(body)).toEqual({ ids: ['FR-IMP-07', 'NFR-REL-07'], problems: [] });
	});

	it('accepts "None:" with a reason', () => {
		expect(
			checkPullRequest('## Requirements\nNone: bumps a CI action, no behaviour change.').problems
		).toEqual([]);
	});

	it('rejects a missing section, a bare "None:" and a short reason', () => {
		expect(checkPullRequest('Fixes stuff').problems).toHaveLength(1);
		expect(checkPullRequest('## Requirements\nNone:').problems).toHaveLength(1);
		expect(checkPullRequest('## Requirements\nNone: typo').problems).toHaveLength(1);
	});

	it('rejects IDs without acceptance criteria', () => {
		expect(checkPullRequest('## Requirements\nFR-IMP-07').problems).toEqual([
			'Requirement IDs are listed, but the "## Acceptance criteria" section is missing or empty.'
		]);
	});

	it('ignores IDs and "None:" lines inside HTML comments', () => {
		const body =
			'## Requirements\n<!-- e.g. FR-IMP-07\nNone: this example does not count -->\n## Acceptance criteria\n<!-- FR-IMP-07 -->';
		expect(checkPullRequest(body)).toEqual({
			ids: [],
			problems: ['The "Requirements" section lists no requirement IDs. List the IDs, or write "None: <why>".']
		});
	});

	it('fails the untouched pull request template', () => {
		expect(checkPullRequest(TEMPLATE).problems).not.toEqual([]);
	});

	it('passes the template once it is filled in', () => {
		const filled = TEMPLATE.replace('## Requirements\n', '## Requirements\n\n- FR-IMP-07\n').replace(
			'## Acceptance criteria covered\n',
			'## Acceptance criteria covered\n\n- FR-IMP-07: a file with broken games imports the rest.\n'
		);
		expect(checkPullRequest(filled)).toEqual({ ids: ['FR-IMP-07'], problems: [] });
	});
});
