// `pnpm notices [--target <triple>]`: writes the list of everything in the app that has a licence, with the texts, to
// apps/desktop/licences/third-party.json. The installers carry it and the About screen shows it (FR-APP-15, ADR 0025).
import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { parseArgs } from 'node:util';
import { thirdPartyRows } from './licences.ts';
import { tomlTableValue } from './release-version.ts';
import { isLicenceFile, notices, type Licensed } from './notices.ts';
import {
	cratesFor,
	npmPackages,
	packagesImported,
	packagesInBundle,
	read,
	root,
	type Located
} from './shipped.ts';

const { values } = parseArgs({ options: { target: { type: 'string' } } });

/** What `rustc` builds for when nobody says otherwise. */
function hostTarget(): string {
	const host = /^host: (.+)$/m.exec(execFileSync('rustc', ['-vV'], { cwd: root, encoding: 'utf8' }))?.[1];
	if (!host) throw new Error('rustc does not say which computer this is');
	return host.trim();
}

const withFiles = (p: Located): Licensed => ({
	...p,
	files: readdirSync(p.folder, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile())
		.map((entry) => relative(p.folder, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
		.filter(isLicenceFile)
		// The package's own come before those of what it holds.
		.sort((a, b) => a.split('/').length - b.split('/').length || (a < b ? -1 : 1))
		.map((path) => ({ path, text: readFileSync(join(p.folder, path), 'utf8') }))
});

const texts = join(import.meta.dirname, '../licence-texts');
const standard = new Map(
	readdirSync(texts).map((file) => [file.replace(/\.txt$/, ''), readFileSync(join(texts, file), 'utf8')])
);
const licence = read('LICENSE');
standard.set('GPL-3.0', licence);

const config = JSON.parse(read('apps/desktop/tauri.conf.json')) as { productName: string; version: string };
const repository = tomlTableValue(read('Cargo.toml'), 'workspace.package', 'repository');
if (!repository) throw new Error('Cargo.toml has no repository');

const list = notices({
	app: {
		name: config.productName,
		version: config.version,
		licence: 'GPL-3.0-or-later',
		source: repository,
		texts: [licence, read('LICENSE-APP-STORE.md')]
	},
	crates: cratesFor(values.target ?? hostTarget()).map(withFiles),
	npm: npmPackages().map(withFiles),
	inUi: new Set([...packagesInBundle(), ...packagesImported()].map(({ name }) => name)),
	rows: thirdPartyRows(read('THIRD_PARTY.md')),
	standard
});

const folder = join(root, 'apps/desktop/licences');
mkdirSync(folder, { recursive: true });
const file = join(folder, 'third-party.json');
const json = JSON.stringify(list);
writeFileSync(file, json);
console.log(
	`${file}: ${list.parts.length} parts, ${list.packages.length} packages, ${list.texts.length} texts, ` +
		`${Math.round(json.length / 1000)} kB`
);
