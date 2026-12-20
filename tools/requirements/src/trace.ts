import { idsIn } from './ids.ts';

/** A test (or story) that says which requirements it verifies. */
export interface TaggedTest {
	ids: string[];
	/** The test's name, or the tag's own position when no test follows it. */
	name: string;
	file: string;
	/** 1-based line of the test declaration, or of the tag when no test follows it. */
	line: number;
}

/** A slice spec in docs/specs and the requirements its front matter lists. */
export interface Spec {
	file: string;
	ids: string[];
	problems: string[];
}

/**
 * Tag syntax: a comment that starts with `Verifies:` and lists IDs, such as `// Verifies: FR-IMP-08, NFR-REL-07`
 * (also `///`, `#`, `*` and `<!-- -->`). The tag applies to the next test declaration within a few lines: a
 * Rust `fn`, a `describe`/`it`/`test` call, a Storybook `<Story name>` or exported story, or, in a CI workflow,
 * the next step's `name:` or `run:`. `Verifies:` in the middle of a sentence is not a tag.
 */
const TAG = /^\s*(?:\/\/+!?|#|\/?\*+|<!--)\s*Verifies:\s*(.+)$/;
const CODE_DECLARATIONS: RegExp[] = [
	/\bfn\s+([A-Za-z_][A-Za-z0-9_]*)/,
	/\b(?:describe|it|test)(?:\.(?:each|for)\(.*?\)|\.[a-z]+)*\(\s*(['"`])(.+?)\1/,
	/<Story\b[^>]*\bname=(["'])(.+?)\1/,
	/\bexport\s+const\s+([A-Z][A-Za-z0-9_]*)\s*(?::|=)/
];
const WORKFLOW_DECLARATIONS: RegExp[] = [/^\s*(?:-\s+)?(?:name|run):\s*(.+?)\s*$/];
const LOOKAHEAD = 6;

/** Files that can hold tagged tests: source code and CI workflows. Docs only describe the syntax. */
export function canHoldTests(file: string): boolean {
	return /\.(rs|ts|js|mjs|cjs|svelte)$/.test(file) || /^\.github\/workflows\/.+\.ya?ml$/.test(file);
}

function testNameAt(line: string, patterns: RegExp[]): string | undefined {
	for (const pattern of patterns) {
		const match = pattern.exec(line);
		if (match) return match[match.length - 1];
	}
	return undefined;
}

/** Finds `Verifies:` tags in a source file or workflow and the test each one belongs to. */
export function findTaggedTests(file: string, text: string): TaggedTest[] {
	if (!canHoldTests(file)) return [];
	const patterns = /\.ya?ml$/.test(file) ? WORKFLOW_DECLARATIONS : CODE_DECLARATIONS;
	const lines = text.split('\n');
	const tests: TaggedTest[] = [];
	lines.forEach((line, index) => {
		const tag = TAG.exec(line);
		if (!tag) return;
		const ids = idsIn(tag[1]!);
		if (ids.length === 0) return;
		for (let j = index + 1; j <= index + LOOKAHEAD && j < lines.length; j++) {
			const name = testNameAt(lines[j]!, patterns);
			if (name !== undefined) {
				tests.push({ ids, name, file, line: j + 1 });
				return;
			}
		}
		tests.push({ ids, name: `${file}:${index + 1}`, file, line: index + 1 });
	});
	return tests;
}

/** Reads a spec's front matter: `requirements: [FR-IMP-01, FR-IMP-02]` or a YAML list under `requirements:`. */
export function parseSpec(file: string, text: string): Spec {
	const front = /^---\n([\s\S]*?)\n---/.exec(text);
	if (!front) return { file, ids: [], problems: [`${file} has no front matter with a requirements list`] };
	const block = /^requirements:\s*(.*(?:\n\s+-.*)*)/m.exec(front[1]!);
	const ids = block ? idsIn(block[1]!) : [];
	return {
		file,
		ids,
		problems: ids.length === 0 ? [`${file} lists no requirement IDs in its front matter`] : []
	};
}
