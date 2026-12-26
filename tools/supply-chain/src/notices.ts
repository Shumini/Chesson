// Pure parts of the list of licences in the app (FR-APP-15): what is in it, and which licence texts belong to what. No
// I/O here.
import { parseSpdx, rowLicence, type Expr, type Row, type Shipped } from './licences.ts';

/** A part of the app that has a licence. */
export interface Notice {
	name: string;
	/** `null` for parts without versions, such as pictures. */
	version: string | null;
	/** An SPDX expression. */
	licence: string;
	authors: string;
	/** The address of its source or home page. */
	source: string | null;
	/** Places in `Notices.texts`. */
	texts: number[];
}

/** The list as the app reads it. */
export interface Notices {
	/** Chesson itself, then art, sounds and programs: what is in the app and isn't a package. */
	parts: Notice[];
	/** The crates and npm packages. */
	packages: Notice[];
	/** Every licence text once. */
	texts: string[];
}

/** A shipped package with the licence files that came with it. */
export interface Licensed extends Shipped {
	source: string;
	authors: string[];
	files: { path: string; text: string }[];
}

/** Folders in a package whose files aren't in the app, or are packages of their own. */
const NOT_SHIPPED = /(?:^|\/)(?:node_modules|tests?|benches|examples|fuzz)\//;

/**
 * Whether a file of a package, by its path in there, is its licence or a notice that has to go with it. Some packages
 * hold code of others in a folder with a licence of its own, such as the Unicode tables of `regex-syntax`.
 */
export function isLicenceFile(path: string): boolean {
	const name = path.slice(path.lastIndexOf('/') + 1);
	return (
		/^(?:licen[cs]es?|copying|copyright|unlicense|notices?)(?:[-_.]|$)/i.test(name) &&
		!/\.(?:rs|toml|json|ya?ml|js|ts|html|tpl|hbs)$/i.test(name) &&
		!NOT_SHIPPED.test(path)
	);
}

/** How long a text must be to be a licence, in characters. The shortest one in use, ISC, has about 700. */
const SHORTEST_LICENCE = 500;

/** The standard text for each licence that a package may have without a file. */
const STANDARD_TEXT: Record<string, string> = {
	MIT: 'MIT',
	'BSD-3-Clause': 'BSD-3-Clause',
	'BSL-1.0': 'BSL-1.0',
	'MPL-2.0': 'MPL-2.0',
	'CC0-1.0': 'CC0-1.0',
	'CC-BY-SA-4.0': 'CC-BY-SA-4.0',
	'GPL-3.0-or-later': 'GPL-3.0',
	// "Or later": the app is under version 3, and so is what it takes from there.
	'GPL-2.0-or-later': 'GPL-3.0'
};

/** The standard texts that meet an expression: the first side of an OR that has them, and every side of an AND. */
export function standardTexts(licence: string): string[] {
	const pick = (e: Expr): string[] | undefined => {
		if ('id' in e) return STANDARD_TEXT[e.id] === undefined ? undefined : [STANDARD_TEXT[e.id]!];
		if ('or' in e) return e.or.map(pick).find((texts) => texts !== undefined);
		const all = e.and.map(pick);
		return all.every((texts) => texts !== undefined) ? all.flat() : undefined;
	};
	const texts = pick(parseSpdx(licence));
	if (!texts) throw new Error(`no standard text for the licence ${licence}`);
	return texts;
}

/** `Ann Example <ann@example.org> (https://example.org)` without the addresses. */
const nameOf = (author: string): string => author.replaceAll(/\s*(?:<[^>]*>|\([^)]*\))/g, '').trim();

/** A cell of THIRD_PARTY.md as plain text. */
const plain = (markdown: string): string =>
	markdown.replaceAll(/\[([^\]]+)\]\([^)]*\)/g, '$1').replaceAll('`', '');

/** Whether a row of THIRD_PARTY.md is about this package, or about files in it. */
const isAbout = (row: Row, name: string): boolean =>
	row.names.some((named) => named === name || named.startsWith(`${name}/`));

export function notices(input: {
	/** Chesson itself. */
	app: { name: string; version: string; licence: string; source: string; texts: string[] };
	crates: Licensed[];
	npm: Licensed[];
	/** The names of the npm packages that are in the UI's JavaScript or stylesheets. */
	inUi: ReadonlySet<string>;
	rows: Row[];
	/** The standard texts, by the names in `STANDARD_TEXT`. */
	standard: ReadonlyMap<string, string>;
}): Notices {
	const texts: string[] = [];
	const places = new Map<string, number>();
	/** Finds the text also where only its line breaks differ. */
	const place = (text: string): number => {
		const clean = text
			.replaceAll('\r\n', '\n')
			.replace(/^\uFEFF/, '')
			.trim();
		const key = clean.replaceAll(/\s+/g, ' ');
		const known = places.get(key);
		if (known !== undefined) return known;
		places.set(key, texts.push(clean) - 1);
		return texts.length - 1;
	};
	const placesOf = (found: string[]): number[] => [...new Set(found.map(place))];
	const standard = (licence: string, name: string, authors: string): string[] =>
		standardTexts(licence).map((id) => {
			const text = input.standard.get(id);
			if (text === undefined) throw new Error(`the standard text ${id} is missing`);
			const holders = `the authors of ${name}${authors === '' ? '' : `: ${authors}`}`;
			return text.replace(/<year> <(?:copyright holders|owner)>\.?/, holders);
		});

	const { app, rows } = input;
	const shipped = [
		...input.crates,
		...input.npm.filter(({ name }) => input.inUi.has(name) || rows.some((row) => isAbout(row, name)))
	];
	const packages = shipped
		.map((p): Notice => {
			const row = rows.find((row) => isAbout(row, p.name));
			const licence = p.licence ?? (row && rowLicence(row.licence));
			if (licence === undefined) throw new Error(`${p.name} has no licence`);
			const authors = p.authors.map(nameOf).join(', ');
			// Some files only name the licences.
			const isWhole = p.files.some(
				(file) => !file.path.includes('/') && file.text.length >= SHORTEST_LICENCE
			);
			const found = p.files.map(({ text }) => text);
			return {
				name: p.name,
				version: p.version,
				licence,
				authors,
				source: p.source,
				texts: placesOf(isWhole ? found : [...found, ...standard(licence, p.name, authors)])
			};
		})
		.sort((a, b) => a.name.localeCompare(b.name, 'en') || a.version!.localeCompare(b.version!, 'en'));

	const parts = rows
		.filter((row) => !shipped.some(({ name }) => isAbout(row, name)))
		.map((row): Notice => {
			// What stands in brackets says where the files are.
			const name = plain(row.component.replace(/\s*\(.*$/, ''));
			const licence = rowLicence(row.licence);
			const authors = plain(row.author);
			return {
				name,
				version: null,
				licence,
				authors,
				source: /\]\((https:[^)]+)\)/.exec(row.component)?.[1] ?? null,
				texts: placesOf(standard(licence, name, authors))
			};
		});
	const self: Notice = {
		name: app.name,
		version: app.version,
		licence: app.licence,
		authors: `The ${app.name} authors`,
		source: app.source,
		texts: placesOf(app.texts)
	};
	return { parts: [self, ...parts], packages, texts };
}
