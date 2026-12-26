// The release workflow takes its files from the artifacts of the CI run it calls. A pull request that changes CI
// does not run the release (it would run the whole CI matrix twice), so these tests read both workflows and check
// what the release relies on: docs/specs/release-drafts.md, "Dry runs".
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const workflow = (name: string) =>
	readFileSync(new URL(`../../../.github/workflows/${name}`, import.meta.url), 'utf8');
const CI = workflow('ci.yml');
const RELEASE = workflow('release.yml');

/** Each step of `text` that uses `action`, as its lines from the step's `-` to the next step. */
function stepsUsing(text: string, action: string): string[] {
	const lines = text.split('\n');
	const steps: string[] = [];
	lines.forEach((line, at) => {
		const uses = /^(\s*)(- )?uses: ([^@\s]+)@/.exec(line);
		if (uses?.[3] !== action) return;
		const lead = uses[1] ?? '';
		// The column of the step's `-`: on this line, or two columns left of a key under it.
		const dash = uses[2] ? lead.length : lead.length - 2;
		let start = at;
		while (start > 0 && !lines[start]?.startsWith(`${' '.repeat(dash)}- `)) start -= 1;
		let end = at + 1;
		while (end < lines.length) {
			const next = lines[end] ?? '';
			if (next.trim() !== '' && next.length - next.trimStart().length <= dash) break;
			end += 1;
		}
		steps.push(lines.slice(start, end).join('\n'));
	});
	return steps;
}

/** The value of `key` in a step's `with:` block, without quotes. */
function input(step: string, key: string): string | undefined {
	const value = new RegExp(`^\\s+${key}: (.+)$`, 'm').exec(step)?.[1]?.trim();
	return value?.replace(/^(['"])(.*)\1$/, '$2');
}

/** A download pattern's alternatives: `{a,b}` gives `a` and `b`. */
function alternatives(pattern: string): string[] {
	const braces = /^\{(.*)\}$/.exec(pattern);
	return braces?.[1] ? braces[1].split(',') : [pattern];
}

/** Whether a text fits a pattern in which each match of `open` stands for any text. */
function fits(pattern: string, open: RegExp, text: string): boolean {
	const source = pattern
		.split(open)
		.map((part) => part.replace(/[.+?^${}()|[\]\\]/g, '\\$&'))
		.join('.*');
	return new RegExp(`^${source}$`).test(text);
}

/** Whether an artifact name, in which each `${{ … }}` can become any text, can match a glob. */
function matches(glob: string, name: string): boolean {
	const placeholder = /\$\{\{[^}]*\}\}/g;
	return (
		fits(glob, /\*/g, name.replace(placeholder, 'any')) ||
		fits(name, placeholder, glob.replaceAll('*', 'any'))
	);
}

const uploaded = [
	...stepsUsing(CI, 'actions/upload-artifact'),
	...stepsUsing(RELEASE, 'actions/upload-artifact')
]
	.map((step) => input(step, 'name'))
	.filter((name) => name !== undefined);

describe('the release workflow and the CI workflow it calls', () => {
	it('finds the steps and their inputs it reads', () => {
		const sample = [
			'    steps:',
			'      - uses: actions/upload-artifact@abc # v5',
			'        with:',
			"          name: 'sbom'",
			'      - name: Second',
			'        uses: actions/upload-artifact@abc # v5',
			'        with:',
			'          name: installers-${{ runner.os }}',
			'      - run: echo done'
		].join('\n');
		const steps = stepsUsing(sample, 'actions/upload-artifact');
		expect(steps.map((step) => input(step, 'name'))).toEqual(['sbom', 'installers-${{ runner.os }}']);
		expect(alternatives('{installers-*,sbom}')).toEqual(['installers-*', 'sbom']);
		expect(matches('installers-*', 'installers-${{ runner.os }}')).toBe(true);
		expect(matches('installers-macOS-*', 'installers-${{ runner.os }}-${{ runner.arch }}')).toBe(true);
		expect(matches('sbom', 'sbom-ui')).toBe(false);
	});

	it('calls CI with the release input, which CI declares', () => {
		expect(CI).toMatch(/\n {2}workflow_call:\n {4}inputs:\n {6}release:\n/);
		expect(RELEASE).toMatch(/uses: \.\/\.github\/workflows\/ci\.yml\n\s+with:\n\s+release: true\n/);
	});

	// Verifies: NFR-SEC-05
	it('downloads only artifacts that a job uploads, and both the installers and the SBOMs', () => {
		const downloads = stepsUsing(RELEASE, 'actions/download-artifact');
		expect(downloads.length).toBeGreaterThan(0);
		const wanted = downloads.flatMap((step) => {
			const pattern = input(step, 'pattern');
			return pattern ? alternatives(pattern) : [input(step, 'name') ?? ''];
		});
		for (const glob of wanted) {
			expect(
				uploaded.filter((name) => matches(glob, name)),
				glob
			).not.toEqual([]);
		}
		for (const kind of ['installers-Linux-*', 'installers-Windows-*', 'installers-macOS-*', 'sbom']) {
			expect(wanted).toContain(kind);
		}
	});

	// Verifies: NFR-SEC-05, NFR-FLEX-03
	it('requires every kind of installer that CI collects, and an SBOM of each', () => {
		const collected = [...CI.matchAll(/^\s+(?:\w+\) )?kinds="([^"]+)"/gm)].flatMap(
			(match) => match[1]?.split(' ') ?? []
		);
		const required = /for end in ([^;]+); do/.exec(RELEASE)?.[1]?.split(/[\s\\]+/) ?? [];
		expect(new Set(collected)).toEqual(
			new Set(['deb', 'rpm', 'AppImage', 'msi', 'exe', 'dmg', 'app.tar.gz'])
		);
		for (const kind of [...collected, 'cdx.json']) {
			expect(
				required.filter((end) => end.endsWith(`.${kind}`)),
				kind
			).not.toEqual([]);
		}
	});
});
