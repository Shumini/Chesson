import { describe, expect, it } from 'vitest';
import { canHoldTests, findTaggedTests, parseSpec } from '../src/trace.ts';

const lines = (...l: string[]) => l.join('\n');

describe('findTaggedTests', () => {
	it('ties a tag to the Rust test below its attributes', () => {
		const text = lines(
			'mod tests {',
			'    // Verifies: FR-IMP-07, NFR-REL-07',
			'    #[test]',
			'    fn broken_games_are_reported() {}',
			'}'
		);
		expect(findTaggedTests('crates/chess-core/src/pgn.rs', text)).toEqual([
			{
				ids: ['FR-IMP-07', 'NFR-REL-07'],
				name: 'broken_games_are_reported',
				file: 'crates/chess-core/src/pgn.rs',
				line: 4
			}
		]);
	});

	it('reads vitest describe, it, test and each', () => {
		const text = lines(
			'// Verifies: FR-REV-19',
			"describe('keyboard navigation', () => {",
			'\t// Verifies: NFR-A11Y-02',
			"\tit.each([1, 2])('moves %s squares', () => {});",
			'\t// Verifies: FR-REV-20',
			'\ttest(`copies the FEN`, () => {});',
			'});'
		);
		expect(findTaggedTests('a.test.ts', text).map((t) => t.name)).toEqual([
			'keyboard navigation',
			'moves %s squares',
			'copies the FEN'
		]);
	});

	it('reads each with nested calls, and modifiers such as skip', () => {
		const text = lines(
			'// Verifies: NFR-A11Y-01',
			"describe.each(Object.entries(themes))('%s theme', (_name, theme) => {",
			'\t// Verifies: NFR-A11Y-04',
			"\tit.skip('is colour-blind safe', () => {});",
			'});'
		);
		expect(findTaggedTests('a.test.ts', text).map((t) => [t.name, t.line])).toEqual([
			['%s theme', 2],
			['is colour-blind safe', 4]
		]);
	});

	it('reads Storybook stories in Svelte and TypeScript', () => {
		const svelte = lines('<!-- Verifies: NFR-A11Y-01 -->', '<Story name="Focus ring" />');
		const csf = lines('// Verifies: NFR-A11Y-04', 'export const HighContrast: Story = {};');
		expect(findTaggedTests('Board.stories.svelte', svelte)[0]?.name).toBe('Focus ring');
		expect(findTaggedTests('Board.stories.ts', csf)[0]?.name).toBe('HighContrast');
	});

	it('reads CI workflow steps by name or command', () => {
		const text = lines(
			'      # Verifies: NFR-MNT-03',
			'      - run: cargo clippy --workspace --all-targets --locked',
			'      # Verifies: NFR-A11Y-01',
			'      - name: Storybook tests',
			'        run: pnpm test:storybook'
		);
		expect(findTaggedTests('.github/workflows/ci.yml', text).map((t) => t.name)).toEqual([
			'cargo clippy --workspace --all-targets --locked',
			'Storybook tests'
		]);
	});

	it('falls back to the tag position when no test follows within six lines', () => {
		const text = lines('// Verifies: FR-IMP-01', '', '', '', '', '', '', 'fn too_far() {}');
		expect(findTaggedTests('a.rs', text)).toEqual([
			{ ids: ['FR-IMP-01'], name: 'a.rs:1', file: 'a.rs', line: 1 }
		]);
	});

	it('needs the tag at the start of a comment', () => {
		const text = lines(
			' * Tag syntax: `Verifies: FR-IMP-08`.',
			"const s = 'Verifies: FR-IMP-08';",
			"it('x', () => {});"
		);
		expect(findTaggedTests('a.ts', text)).toEqual([]);
	});

	it('skips tags without IDs and files that cannot hold tests', () => {
		expect(findTaggedTests('a.rs', '// Verifies: nothing yet\nfn x() {}')).toEqual([]);
		expect(findTaggedTests('docs/requirements/README.md', '// Verifies: FR-IMP-01\nfn example() {}')).toEqual(
			[]
		);
	});
});

describe('canHoldTests', () => {
	it('accepts code and workflows, not docs or other YAML', () => {
		expect(canHoldTests('a.svelte')).toBe(true);
		expect(canHoldTests('.github/workflows/ci.yml')).toBe(true);
		expect(canHoldTests('.github/dependabot.yml')).toBe(false);
		expect(canHoldTests('docs/specs/import.md')).toBe(false);
	});
});

describe('parseSpec', () => {
	it('reads an inline list', () => {
		const spec = parseSpec(
			'docs/specs/import.md',
			'---\ntitle: Import\nrequirements: [FR-IMP-06, FR-IMP-07]\n---\n# Import'
		);
		expect(spec).toEqual({ file: 'docs/specs/import.md', ids: ['FR-IMP-06', 'FR-IMP-07'], problems: [] });
	});

	it('reads a YAML list and stops at the next key', () => {
		const spec = parseSpec(
			'docs/specs/import.md',
			'---\nrequirements:\n  - FR-IMP-06 # files and folders\n  - NFR-PERF-12\nissues: [FR-IMP-99]\n---\n'
		);
		expect(spec.ids).toEqual(['FR-IMP-06', 'NFR-PERF-12']);
	});

	it('reports a spec with no front matter or no IDs', () => {
		expect(parseSpec('docs/specs/a.md', '# No front matter').problems).toEqual([
			'docs/specs/a.md has no front matter with a requirements list'
		]);
		expect(parseSpec('docs/specs/b.md', '---\nrequirements: []\n---\n').problems).toEqual([
			'docs/specs/b.md lists no requirement IDs in its front matter'
		]);
	});
});
