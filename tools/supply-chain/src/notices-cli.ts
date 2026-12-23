// `pnpm notices [--target <triple>]`: writes the list of everything in the app that has a licence, with the texts, to
// apps/desktop/licences/third-party.json. The installers carry it and the About screen shows it (FR-APP-15, ADR 0025).
import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { thirdPartyRows } from './licences.ts';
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
	files: readdirSync(p.folder, { withFileTypes: true })
		.filter((entry) => entry.isFile() && isLicenceFile(entry.name))
		.map((entry) => entry.name)
		.sort()
		.map((name) => readFileSync(join(p.folder, name), 'utf8'))
});

const texts = join(import.meta.dirname, '../licence-texts');
const standard = new Map(
	readdirSync(texts).map((file) => [file.replace(/\.txt$/, ''), readFileSync(join(texts, file), 'utf8')])
);
const licence = read('LICENSE');
standard.set('GPL-3.0', licence);

const list = notices({
	app: {
		version: (JSON.parse(read('apps/desktop/tauri.conf.json')) as { version: string }).version,
		licence: 'GPL-3.0-or-later',
		source: 'https://github.com/Shumini/Chesson',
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
