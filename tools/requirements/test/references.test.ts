import { describe, expect, it } from 'vitest';
import { findReferences, isScannedFile } from '../src/references.ts';

describe('findReferences', () => {
	it('reports each mention with its 1-based line', () => {
		const text = 'first line\n// Implements FR-IMP-07 and FR-IMP-08\nsee FR-IMP-07';
		expect(findReferences('a.rs', text)).toEqual([
			{ id: 'FR-IMP-07', file: 'a.rs', line: 2 },
			{ id: 'FR-IMP-08', file: 'a.rs', line: 2 },
			{ id: 'FR-IMP-07', file: 'a.rs', line: 3 }
		]);
	});
});

describe('isScannedFile', () => {
	it.each([
		'crates/store/src/lib.rs',
		'apps/ui/src/routes/+page.svelte',
		'docs/specs/import.md',
		'.github/workflows/ci.yml',
		'Cargo.toml'
	])('scans %s', (path) => {
		expect(isScannedFile(path)).toBe(true);
	});

	it.each([
		'pnpm-lock.yaml',
		'Cargo.lock',
		'apps/ui/src/lib/bindings.ts',
		'tools/requirements/test/pr.test.ts',
		'apps/ui/static/piece.svg',
		'docs/screenshots/board.png'
	])('skips %s', (path) => {
		expect(isScannedFile(path)).toBe(false);
	});
});
