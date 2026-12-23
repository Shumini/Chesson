import { describe, expect, it } from 'vitest';
import {
	bundledPackages,
	check,
	denyAllowList,
	importedPackages,
	isNonCommercialOrNoDerivatives,
	parseSpdx,
	rowLicence,
	shippedCrates,
	shipsInUi,
	spdxAllowed,
	thirdPartyRows,
	type Row,
	type Shipped
} from '../src/licences.ts';

const CODE = ['MIT', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'GPL-3.0-or-later', 'Unicode-3.0'];

// Verifies: NFR-LEG-02
describe('SPDX expressions', () => {
	const allowed = new Set(CODE);

	it('meets an OR with one side and an AND with every side', () => {
		expect(spdxAllowed('MIT OR Apache-2.0', allowed)).toBe(true);
		expect(spdxAllowed('LGPL-2.1-only OR MIT', allowed)).toBe(true);
		expect(spdxAllowed('(MIT OR Apache-2.0) AND Unicode-3.0', allowed)).toBe(true);
		expect(spdxAllowed('MIT AND BSD-4-Clause', allowed)).toBe(false);
		expect(spdxAllowed('SSPL-1.0', allowed)).toBe(false);
	});

	it('reads exceptions, the old slash form and odd spacing', () => {
		expect(spdxAllowed('Apache-2.0 WITH LLVM-exception', allowed)).toBe(true);
		expect(spdxAllowed('GPL-2.0-only WITH Classpath-exception-2.0', allowed)).toBe(false);
		expect(spdxAllowed('MIT/Apache-2.0', allowed)).toBe(true);
		expect(spdxAllowed('Apache-2.0 / MIT', allowed)).toBe(true);
		expect(parseSpdx('(MIT OR Apache-2.0)AND Unicode-3.0')).toEqual({
			and: [{ or: [{ id: 'MIT' }, { id: 'Apache-2.0' }] }, { id: 'Unicode-3.0' }]
		});
	});

	it('refuses what it cannot read', () => {
		expect(spdxAllowed('', allowed)).toBe(false);
		expect(spdxAllowed('MIT OR', allowed)).toBe(false);
		expect(spdxAllowed('(MIT', allowed)).toBe(false);
		expect(() => parseSpdx('MIT Apache-2.0')).toThrow(/unexpected "Apache-2.0"/);
	});

	it('spots NonCommercial and NoDerivatives licences', () => {
		for (const text of [
			'CC-BY-NC-4.0',
			'CC-BY-NC-SA-4.0',
			'CC-BY-ND-4.0',
			'CC-BY-NC-ND-3.0',
			'CC BY-NC-SA'
		]) {
			expect(isNonCommercialOrNoDerivatives(text.replaceAll(' ', '-')), text).toBe(true);
		}
		expect(isNonCommercialOrNoDerivatives('Creative Commons NonCommercial')).toBe(true);
		for (const text of ['CC-BY-SA-4.0', 'CC-BY-4.0', 'CC0-1.0', 'OFL-1.1', 'MIT']) {
			expect(isNonCommercialOrNoDerivatives(text), text).toBe(false);
		}
	});
});

// Verifies: NFR-LEG-02
describe('reading the inputs', () => {
	it('reads the allow list from deny.toml', () => {
		const toml = `[advisories]\nversion = 2\n\n[licenses]\nversion = 2\nallow = [\n    "MIT", # common\n    "Apache-2.0",\n]\n\n[bans]\nwildcards = "deny"\n`;
		expect(denyAllowList(toml)).toEqual(['MIT', 'Apache-2.0']);
		expect(() => denyAllowList('[bans]\n')).toThrow(/allow list/);
	});

	it('walks the normal dependencies of the shell crate, leaving out build and dev dependencies', () => {
		const pkg = (name: string, license: string | null = 'MIT') => ({
			id: name,
			name,
			version: '1.0.0',
			license
		});
		const dep = (to: string, kind: string | null = null) => ({ pkg: to, dep_kinds: [{ kind }] });
		const meta = {
			packages: [
				pkg('chesson-desktop'),
				pkg('chesson-core'),
				pkg('tauri'),
				pkg('serde'),
				pkg('cc'),
				pkg('proptest'),
				pkg('odd', null)
			],
			workspace_members: ['chesson-desktop', 'chesson-core'],
			resolve: {
				nodes: [
					{ id: 'chesson-desktop', deps: [dep('chesson-core'), dep('tauri'), dep('cc', 'build')] },
					{ id: 'chesson-core', deps: [dep('serde'), dep('proptest', 'dev')] },
					{ id: 'tauri', deps: [dep('serde'), dep('odd')] },
					{ id: 'serde', deps: [] },
					{ id: 'odd', deps: [] }
				]
			}
		};
		const names = shippedCrates(meta, 'chesson-desktop').map((c) => [c.name, c.licence]);
		expect(names.sort()).toEqual([
			['odd', undefined],
			['serde', 'MIT'],
			['tauri', 'MIT']
		]);
		expect(() => shippedCrates(meta, 'nope')).toThrow(/no workspace crate/);
	});

	it('finds the packages in the bundle from source map paths', () => {
		expect(
			bundledPackages([
				'../../../../node_modules/.pnpm/svelte@5.61.0_@typescript-eslint+types@8.76.0/node_modules/svelte/src/internal/client/index.js',
				'../../../../node_modules/.pnpm/@sveltejs+kit@3.5.3_@sveltejs+vite-plugin-svelte@7.3.3/node_modules/@sveltejs/kit/src/runtime/client.js',
				'../../../../node_modules/.pnpm/svelte@5.61.0_@typescript-eslint+types@8.76.0/node_modules/svelte/src/index.js',
				'../../src/lib/board/Chessboard.svelte'
			])
		).toEqual([
			{ name: 'svelte', version: '5.61.0' },
			{ name: '@sveltejs/kit', version: '3.5.3' }
		]);
	});

	it('finds the packages UI source imports by name, stylesheets included', () => {
		const svelte = `<script lang="ts">
	import { onMount } from 'svelte';
	import type { Api } from '@tauri-apps/api/core';
	import { type Foo, bar } from 'bits-ui';
	import '@lichess-org/chessground/assets/chessground.base.css';
	import Board from '#lib/board/Chessboard.svelte';
	import { goto } from '$app/navigation';
	import local from './local.ts';
	export { x } from '@lucide/svelte/icons/x';
	const lazy = await import('mode-watcher');
</script>`;
		expect(importedPackages('lib/a.svelte', svelte)).toEqual([
			'svelte',
			'bits-ui',
			'@lichess-org/chessground',
			'@lucide/svelte',
			'mode-watcher'
		]);
		const css = `@import 'tailwindcss';\n@import "shadcn-svelte/tailwind.css";\n@import url('./tokens.css');\n@plugin 'some-plugin';`;
		expect(importedPackages('app.css', css)).toEqual(['tailwindcss', 'shadcn-svelte', 'some-plugin']);
	});

	it('leaves tests and stories out of what ships', () => {
		expect(shipsInUi('lib/board/Chessboard.svelte')).toBe(true);
		expect(shipsInUi('lib/board/keyboard.test.ts')).toBe(false);
		expect(shipsInUi('lib/board/board.spec.ts')).toBe(false);
		expect(shipsInUi('stories/chessboard.stories.svelte')).toBe(false);
		expect(shipsInUi('stories/chessboard-positions.ts')).toBe(false);
		expect(shipsInUi('lib/paraglide/server.js')).toBe(false);
		expect(shipsInUi('lib/paraglide/runtime.js')).toBe(true);
	});

	it('reads every table with a Licence column in THIRD_PARTY.md, except under a "(not shipped)" heading', () => {
		const md = `# Third-party material

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| Inter (\`@fontsource-variable/inter\`) | Rasmus Andersson | OFL-1.1 | UI typeface |
| Chesson Regular (\`apps/ui/static/pieces/chesson-regular\`) | Chesson | CC-BY-SA-4.0, proposed until decided ([#42](https://example.com)) | Pieces |

Some prose | with a pipe.

| Name | Notes |
| --- | --- |
| no licence column | ignored |

## Test data (not shipped)

| Data | Source | Licence | Used for |
| --- | --- | --- | --- |
| Perft counts | A wiki | Facts, not copyrightable | Tests |

## Later section

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| Lucide (\`@lucide/svelte\`) | Lucide | ISC | Icons |
`;
		const rows = thirdPartyRows(md);
		expect(rows.map((r) => [r.names, rowLicence(r.licence)])).toEqual([
			[['@fontsource-variable/inter'], 'OFL-1.1'],
			[['apps/ui/static/pieces/chesson-regular'], 'CC-BY-SA-4.0'],
			[['@lucide/svelte'], 'ISC']
		]);
	});
});

// Verifies: NFR-LEG-02
describe('the licence check', () => {
	const crate = (name: string, licence?: string): Shipped => ({
		ecosystem: 'crates.io',
		name,
		version: '1.0.0',
		licence
	});
	const npm = (name: string, licence?: string): Shipped => ({
		ecosystem: 'npm',
		name,
		version: '1.0.0',
		licence
	});
	const row = (component: string, licence: string, ...names: string[]): Row => ({
		author: '',
		component,
		licence,
		names
	});
	const base = {
		shipped: [
			crate('tauri', 'Apache-2.0 OR MIT'),
			npm('svelte', 'MIT'),
			npm('@fontsource-variable/inter', 'OFL-1.1')
		],
		bundled: [{ name: 'svelte', version: '1.0.0' }],
		staticFiles: ['apps/ui/static/pieces/cburnett/wK.svg'],
		rows: [row('cburnett', 'GPL-2.0-or-later', 'apps/ui/static/pieces/cburnett')],
		codeLicences: CODE
	};

	it('passes when everything that ships is allowed and covered', () => {
		expect(check(base)).toEqual([]);
	});

	it('refuses a NonCommercial or NoDerivatives licence anywhere', () => {
		const problems = check({
			...base,
			shipped: [...base.shipped, npm('pieces', 'CC-BY-NC-SA-4.0')],
			rows: [...base.rows, row('Lichess set', 'CC-BY-NC-SA-4.0', 'apps/ui/static/pieces/x')]
		});
		expect(problems).toEqual([
			'THIRD_PARTY.md: Lichess set is under a NonCommercial or NoDerivatives licence',
			'npm pieces@1.0.0 is under a NonCommercial or NoDerivatives licence: CC-BY-NC-SA-4.0'
		]);
	});

	it('holds crates to the code licences and npm packages to code and asset licences', () => {
		const problems = check({
			...base,
			shipped: [...base.shipped, crate('font-crate', 'OFL-1.1'), npm('weird', 'SSPL-1.0')]
		});
		expect(problems).toEqual([
			'crates.io font-crate@1.0.0 has a licence that is not allowed: OFL-1.1',
			'npm weird@1.0.0 has a licence that is not allowed: SSPL-1.0'
		]);
	});

	it('needs a THIRD_PARTY.md row for a package that declares no licence', () => {
		const shipped = [...base.shipped, npm('runed')];
		expect(check({ ...base, shipped })).toEqual([
			'npm runed@1.0.0 declares no licence and THIRD_PARTY.md has no row for it'
		]);
		expect(check({ ...base, shipped, rows: [...base.rows, row('runed', 'MIT', 'runed')] })).toEqual([]);
	});

	it('needs every bundled package to be a production dependency', () => {
		const problems = check({ ...base, bundled: [...base.bundled, { name: 'clsx', version: '2.1.1' }] });
		expect(problems).toHaveLength(1);
		expect(problems[0]).toMatch(/^npm clsx@2\.1\.1 is in the UI bundle but is not a production dependency/);
	});

	it('needs a THIRD_PARTY.md row for every static file, by its path or a folder', () => {
		const staticFiles = [
			...base.staticFiles,
			'apps/ui/static/sounds/move.ogg',
			'apps/ui/static/pieces/cburnett-extra/a.svg'
		];
		expect(check({ ...base, staticFiles })).toEqual([
			'apps/ui/static/sounds/move.ogg ships with the app but no THIRD_PARTY.md row names it or its folder',
			'apps/ui/static/pieces/cburnett-extra/a.svg ships with the app but no THIRD_PARTY.md row names it or its folder'
		]);
	});

	it('needs every package that shipping UI source imports to be a production dependency', () => {
		const imports = [
			{ file: 'apps/ui/src/app.css', name: 'shadcn-svelte' },
			{ file: 'apps/ui/src/lib/a.svelte', name: 'svelte' }
		];
		expect(check({ ...base, imports, uiDependencies: ['svelte'] })).toEqual([
			'apps/ui/src/app.css imports shadcn-svelte, which ships in the UI but is not in apps/ui "dependencies"; ' +
				'move it there so the SBOM and this check cover it'
		]);
		expect(check({ ...base, imports, uiDependencies: ['svelte', 'shadcn-svelte'] })).toEqual([]);
	});

	it('refuses a THIRD_PARTY.md row whose licence is not allowed', () => {
		expect(check({ ...base, rows: [...base.rows, row('Some font', 'Proprietary')] })).toEqual([
			'THIRD_PARTY.md: Some font has a licence that is not allowed: Proprietary'
		]);
	});
});
