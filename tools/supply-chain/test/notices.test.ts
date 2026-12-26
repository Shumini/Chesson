import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { thirdPartyRows } from '../src/licences.ts';
import { isLicenceFile, notices, standardTexts, type Licensed } from '../src/notices.ts';

const root = join(import.meta.dirname, '../../..');
const filler = 'Permission is granted. '.repeat(40);

const ROWS = thirdPartyRows(`
| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| Knights (\`apps/ui/static/pieces/knights\`) | Ann [Example](https://example.org) | GPL-2.0-or-later | Pieces |
| Engine 19 (\`engine\` in the installers; [source](https://example.org/engine/tree/19)) | The engine's authors | GPL-3.0-or-later | Analysis |
| Styles (\`styles/base.css\`) | Ben | MIT | Stylesheet |
| Unnamed (\`unnamed\`) | Cleo | MIT, says its author | Has no licence in its metadata |

## Test data (not shipped)

| Data | Source | Licence | Used for |
| --- | --- | --- | --- |
| Positions | A wiki | CC0-1.0 | Tests |
`);

const STANDARD = new Map([
	['MIT', 'MIT License\n\nCopyright (c) <year> <copyright holders>\n\nPermission'],
	['BSD-3-Clause', 'Copyright (c) <year> <owner>. \n\nRedistribution'],
	['GPL-3.0', 'GNU GENERAL PUBLIC LICENSE']
]);

const file = (text: string, path = 'LICENSE') => ({ path, text });

const pack = (name: string, more: Partial<Licensed> = {}): Licensed => ({
	ecosystem: 'npm',
	name,
	version: '1.0.0',
	licence: 'MIT',
	source: `https://example.org/${name}`,
	authors: [],
	files: [file(`${name} ${filler}`)],
	...more
});

const list = (input: { crates?: Licensed[]; npm?: Licensed[]; inUi?: string[] } = {}) =>
	notices({
		app: {
			name: 'Chesson',
			version: '0.1.0',
			licence: 'GPL-3.0-or-later',
			source: 'https://example.org/chesson',
			texts: ['GNU GENERAL PUBLIC LICENSE', 'Additional permission']
		},
		crates: input.crates ?? [],
		npm: input.npm ?? [],
		inUi: new Set(input.inUi),
		rows: ROWS,
		standard: STANDARD
	});

const textsOf = (result: ReturnType<typeof list>, name: string) =>
	[...result.parts, ...result.packages]
		.find((notice) => notice.name === name)!
		.texts.map((at) => result.texts[at]);

// Verifies: FR-APP-15, NFR-LEG-01
describe('the list of licences in the app', () => {
	it('begins with Chesson, and has every row of THIRD_PARTY.md that ships', () => {
		const { parts } = list();
		expect(parts.map(({ name }) => name)).toEqual(['Chesson', 'Knights', 'Engine 19', 'Styles', 'Unnamed']);
		expect(parts[1]).toMatchObject({ licence: 'GPL-2.0-or-later', authors: 'Ann Example', source: null });
		expect(parts[2]!.source).toBe('https://example.org/engine/tree/19');
		expect(textsOf(list(), 'Chesson')).toEqual(['GNU GENERAL PUBLIC LICENSE', 'Additional permission']);
		expect(textsOf(list(), 'Knights')).toEqual(['GNU GENERAL PUBLIC LICENSE']);
	});

	it('has a row about a package only once, as the package', () => {
		const result = list({ npm: [pack('styles'), pack('unnamed', { licence: undefined })] });
		expect(result.parts.map(({ name }) => name)).toEqual(['Chesson', 'Knights', 'Engine 19']);
		expect(result.packages).toMatchObject([
			{ name: 'styles', version: '1.0.0', licence: 'MIT' },
			{ name: 'unnamed', licence: 'MIT' }
		]);
	});

	it('has every crate, and of the npm packages those in the UI', () => {
		const result = list({
			crates: [pack('zebra'), pack('Ant')],
			npm: [pack('in-the-ui'), pack('build-tool')],
			inUi: ['in-the-ui']
		});
		expect(result.packages.map(({ name }) => name)).toEqual(['Ant', 'in-the-ui', 'zebra']);
	});

	it('keeps a text once, whatever its line breaks are', () => {
		const result = list({
			crates: [
				pack('a', { files: [file(`\uFEFFLicence\r\n${filler}`)] }),
				pack('b', { files: [file(`Licence\n${filler}\n`), file(`Notice ${filler}`, 'NOTICE')] })
			]
		});
		expect(textsOf(result, 'a')).toEqual([`Licence\n${filler.trim()}`]);
		expect(textsOf(result, 'b')).toHaveLength(2);
		expect(new Set(result.texts).size).toBe(result.texts.length);
	});

	it('takes the standard text, with the names of the authors, where a package has none', () => {
		const authors = ['Ann <ann@example.org>', 'Ben (https://example.org)'];
		const result = list({
			crates: [
				pack('bare', { files: [], authors }),
				pack('pointer', { files: [file('MIT OR Apache-2.0')], licence: 'Apache-2.0 OR MIT' }),
				pack('bsd', { files: [], licence: 'BSD-3-Clause' })
			]
		});
		expect(textsOf(result, 'bare')).toEqual([
			'MIT License\n\nCopyright (c) the authors of bare: Ann, Ben\n\nPermission'
		]);
		expect(textsOf(result, 'pointer')).toEqual([
			'MIT OR Apache-2.0',
			'MIT License\n\nCopyright (c) the authors of pointer\n\nPermission'
		]);
		expect(textsOf(result, 'bsd')[0]).toMatch(/^Copyright \(c\) the authors of bsd\s+Redistribution/);
	});

	it('has the licences of code inside a package, which are no licence for the package itself', () => {
		const nested = file(`Unicode ${filler}`, 'src/tables/LICENSE-UNICODE');
		const result = list({
			crates: [pack('own', { files: [file(`Own ${filler}`), nested] }), pack('none', { files: [nested] })]
		});
		expect(textsOf(result, 'own')).toEqual([`Own ${filler.trim()}`, `Unicode ${filler.trim()}`]);
		expect(textsOf(result, 'none')).toHaveLength(2);
		expect(textsOf(result, 'none')[1]).toMatch(/^MIT License/);
	});

	it('refuses a package without any licence, and a licence without a text', () => {
		expect(() => list({ crates: [pack('nothing', { licence: undefined })] })).toThrow(
			'nothing has no licence'
		);
		expect(() => list({ crates: [pack('odd', { licence: 'Zlib', files: [] })] })).toThrow('Zlib');
	});
});

describe('standard texts', () => {
	it('meets one side of an OR and every side of an AND', () => {
		expect(standardTexts('Zlib OR Apache-2.0 OR MIT')).toEqual(['MIT']);
		expect(standardTexts('(Zlib OR MIT) AND BSD-3-Clause')).toEqual(['MIT', 'BSD-3-Clause']);
		expect(() => standardTexts('MIT AND Zlib')).toThrow('no standard text');
	});

	// Verifies: FR-APP-15
	it('has the one of a crate that only Windows needs', () => {
		const texts = join(import.meta.dirname, '../licence-texts');
		// clipboard-win, which only the Windows app has, comes without a file.
		expect(standardTexts('BSL-1.0')).toEqual(['BSL-1.0']);
		expect(readFileSync(join(texts, 'BSL-1.0.txt'), 'utf8')).toMatch(
			/^Boost Software License - Version 1\.0/
		);
	});

	// Verifies: FR-APP-15
	it('are there for every row of THIRD_PARTY.md, and have a place for the names', () => {
		const folder = join(import.meta.dirname, '../licence-texts');
		const there = new Set([...readdirSync(folder).map((file) => file.replace(/\.txt$/, '')), 'GPL-3.0']);
		const rows = thirdPartyRows(readFileSync(join(root, 'THIRD_PARTY.md'), 'utf8'));
		for (const { licence } of rows.filter((row) => !row.names.some((name) => name.startsWith('@')))) {
			for (const id of standardTexts(licence.split(/[,;]/)[0]!)) expect(there).toContain(id);
		}
		for (const id of ['MIT', 'BSD-3-Clause']) {
			expect(readFileSync(join(folder, `${id}.txt`), 'utf8')).toMatch(/<year> <(?:copyright holders|owner)>/);
		}
	});
});

it.each([
	'LICENSE',
	'LICENCE.md',
	'license-mit',
	'LICENSE_APACHE-2.0',
	'COPYING',
	'NOTICE.txt',
	'UNLICENSE',
	'src/tables/LICENSE'
])('takes %s for a licence', (name) => expect(isLicenceFile(name)).toBe(true));

it.each([
	'licenses.rs',
	'README.md',
	'license.json',
	'noticeboard.txt',
	'Cargo.toml',
	'copyrighted',
	'tests/LICENSE',
	'a/node_modules/b/LICENSE',
	'LICENSE/a.txt'
])('takes %s for something else', (name) => expect(isLicenceFile(name)).toBe(false));
