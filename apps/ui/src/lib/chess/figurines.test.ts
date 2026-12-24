import { expect, it } from 'vitest';

const files = import.meta.glob<string>(
	['/src/**/*.{svelte,ts,css}', '/messages/*.json', '!/src/lib/paraglide/**'],
	{
		query: '?raw',
		import: 'default',
		eager: true
	}
);

// Systems draw these characters in fonts of their own, some of them as emoji. Verifies: FR-UI-04
it("draws the pieces in the moves from Chesson's own set, never from the chess characters of a font", () => {
	expect(Object.keys(files).length).toBeGreaterThan(100);
	const chessCharacters = /[\u2654-\u265f]/;
	expect(Object.keys(files).filter((file) => chessCharacters.test(files[file]!))).toEqual([]);
});
