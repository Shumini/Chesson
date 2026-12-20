import { ID_PATTERN } from './ids.ts';

/** One place where a requirement ID is mentioned. */
export interface Reference {
	id: string;
	file: string;
	/** 1-based. */
	line: number;
}

/** Every requirement ID mentioned in `text`, with its line. */
export function findReferences(file: string, text: string): Reference[] {
	const refs: Reference[] = [];
	text.split('\n').forEach((line, index) => {
		for (const match of line.matchAll(ID_PATTERN)) refs.push({ id: match[0], file, line: index + 1 });
	});
	return refs;
}

/** Files whose text is scanned for requirement IDs: source, tests, docs, config and CI. */
export function isScannedFile(path: string): boolean {
	if (/(^|\/)(pnpm-lock\.yaml|Cargo\.lock)$/.test(path)) return false;
	if (path === 'apps/ui/src/lib/bindings.ts') return false;
	// The checker's own tests cite made-up IDs on purpose.
	if (path.startsWith('tools/requirements/test/')) return false;
	return /\.(rs|ts|js|mjs|cjs|svelte|md|toml|ya?ml|json|sql|css|html)$/.test(path);
}
