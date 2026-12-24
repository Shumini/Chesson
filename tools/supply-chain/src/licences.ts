// Pure parts of the licence check (NFR-LEG-02): SPDX expressions, the shipped crates, the packages in the UI bundle,
// THIRD_PARTY.md and the verdict. No I/O here.

/** A package that ships, and the licence its metadata declares. */
export interface Shipped {
	ecosystem: 'crates.io' | 'npm';
	name: string;
	version: string;
	/** An SPDX expression, or undefined when the metadata declares none. */
	licence: string | undefined;
}

/** One row of a table in THIRD_PARTY.md. */
export interface Row {
	component: string;
	author: string;
	licence: string;
	/** Everything in backticks in the component cell: package names and paths. */
	names: string[];
}

/**
 * Licences that assets (fonts, pieces, sounds, data) may carry on top of the code licences, as NFR-LEG-02 lists. npm
 * packages may carry them too, because fonts and icons come from npm.
 */
export const ASSET_LICENCES = ['CC0-1.0', 'CC-BY-4.0', 'CC-BY-SA-4.0', 'OFL-1.1', 'GPL-2.0-or-later'];

/** NonCommercial or NoDerivatives: banned for anything Chesson ships, because the app is sold and may be modified. */
export function isNonCommercialOrNoDerivatives(text: string): boolean {
	return /\bCC-BY(?:-[A-Z]+)*-(?:NC|ND)\b|\bNonCommercial\b|\bNoDerivatives\b|\bNo-?Derivs?\b/i.test(text);
}

/** A licence expression that was read. */
export type Expr = { id: string } | { and: Expr[] } | { or: Expr[] };

/** Parses an SPDX licence expression. Also reads the old `MIT/Apache-2.0` form, which crates still use, as OR. */
export function parseSpdx(text: string): Expr {
	const tokens = text.match(/\(|\)|\/|[^\s()/]+/g) ?? [];
	let at = 0;
	const peek = () => tokens[at];
	const fail = (why: string): never => {
		throw new Error(`cannot read licence "${text}": ${why}`);
	};
	const term = (): Expr => {
		const token = tokens[at++];
		if (token === undefined) return fail('ends too early');
		if (token === '(') {
			const inner = or();
			if (tokens[at++] !== ')') fail('missing )');
			return inner;
		}
		if (/^(AND|OR|WITH|\)|\/)$/i.test(token)) return fail(`unexpected "${token}"`);
		if (peek()?.toUpperCase() === 'WITH') {
			at++;
			const exception = tokens[at++];
			if (exception === undefined || /^[()/]$/.test(exception)) fail('WITH needs an exception');
			return { id: `${token} WITH ${exception}` };
		}
		return { id: token };
	};
	const and = (): Expr => {
		const parts = [term()];
		while (peek()?.toUpperCase() === 'AND') {
			at++;
			parts.push(term());
		}
		return parts.length === 1 ? parts[0]! : { and: parts };
	};
	const or = (): Expr => {
		const parts = [and()];
		while (peek() !== undefined && (peek()!.toUpperCase() === 'OR' || peek() === '/')) {
			at++;
			parts.push(and());
		}
		return parts.length === 1 ? parts[0]! : { or: parts };
	};
	const expr = or();
	if (at !== tokens.length) fail(`unexpected "${tokens[at]}"`);
	return expr;
}

/** Whether an SPDX expression can be met with the allowed licences: one side of each OR, every side of each AND. */
export function spdxAllowed(text: string, allowed: ReadonlySet<string>): boolean {
	const ok = (e: Expr): boolean =>
		'id' in e ? allowed.has(e.id) : 'and' in e ? e.and.every(ok) : e.or.some(ok);
	try {
		return ok(parseSpdx(text));
	} catch {
		return false;
	}
}

/** The `allow` list of `[licenses]` in deny.toml: the licences Chesson's code may depend on. */
export function denyAllowList(denyToml: string): string[] {
	const table = /^\[licenses\]\s*$([\s\S]*?)(?=^\[)/m.exec(`${denyToml}\n[end]`)?.[1] ?? '';
	const list = /^allow\s*=\s*\[([^\]]*)\]/m.exec(table.replaceAll(/#.*$/gm, ''))?.[1];
	if (list === undefined) throw new Error('deny.toml has no [licenses] allow list');
	return [...list.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
}

/** The parts of `cargo metadata` that are read here. */
export interface Metadata {
	packages: {
		id: string;
		name: string;
		version: string;
		license: string | null;
		manifest_path: string;
		repository: string | null;
		authors: string[];
	}[];
	workspace_members: string[];
	resolve: { nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[] };
}

/** What the graph of crates needs of it. */
export type Graph = Omit<Metadata, 'packages'> & {
	packages: Pick<Metadata['packages'][number], 'id' | 'name' | 'version' | 'license'>[];
};

/**
 * The crates that end up in the app: everything the shell crate reaches through normal dependencies, in a
 * `cargo metadata --filter-platform <target>` graph with default features. Build and dev dependencies do not ship;
 * workspace crates are Chesson's own code.
 */
export function shippedCrates(meta: Graph, shell: string): Shipped[] {
	const packages = new Map(meta.packages.map((p) => [p.id, p]));
	const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
	const root = meta.workspace_members.find((id) => packages.get(id)?.name === shell);
	if (!root) throw new Error(`no workspace crate named ${shell}`);
	const seen = new Set<string>();
	const stack = [root];
	while (stack.length > 0) {
		const id = stack.pop()!;
		if (seen.has(id)) continue;
		seen.add(id);
		for (const dep of nodes.get(id)?.deps ?? []) {
			if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
		}
	}
	const members = new Set(meta.workspace_members);
	return [...seen]
		.filter((id) => !members.has(id))
		.map((id) => packages.get(id)!)
		.map((p) => ({
			ecosystem: 'crates.io' as const,
			name: p.name,
			version: p.version,
			licence: p.license ?? undefined
		}));
}

/**
 * The npm packages whose code is in the UI bundle, read from the `sources` of its source maps. pnpm keeps each
 * package in `node_modules/.pnpm/<name>@<version>[_<peers>]/node_modules/<name>/`; a scope's `/` is a `+` there.
 */
export function bundledPackages(sources: string[]): { name: string; version: string }[] {
	const found = new Map<string, { name: string; version: string }>();
	for (const source of sources) {
		const dir = /node_modules\/\.pnpm\/([^/]+)\/node_modules\//.exec(source)?.[1];
		if (!dir) continue;
		const spec = dir.replace(/_.*$/, '').replace('+', '/');
		const at = spec.lastIndexOf('@');
		if (at <= 0) continue;
		const pkg = { name: spec.slice(0, at), version: spec.slice(at + 1) };
		found.set(`${pkg.name}@${pkg.version}`, pkg);
	}
	return [...found.values()];
}

/**
 * Whether a UI source file ships: tests and Storybook stories do not, nor does what Paraglide writes for servers, which
 * a desktop app has no use for.
 */
export function shipsInUi(file: string): boolean {
	return !/(?:^|\/)stories\/|(?:^|\/)paraglide\/server\.|\.(?:test|spec|stories)\.[^/]+$/.test(file);
}

/**
 * The npm packages a UI source file imports by name, from JavaScript, TypeScript and Svelte `import`/`export ... from`
 * statements (type-only imports do not ship) and CSS `@import`s. Relative paths and aliases (`#lib`, `$app`) are
 * left out.
 */
export function importedPackages(file: string, text: string): string[] {
	const specifiers = file.endsWith('.css')
		? [...text.matchAll(/@(?:import|plugin)\s+(?:url\()?\s*['"]([^'"]+)['"]/g)].map((m) => m[1]!)
		: [
				...text.matchAll(
					/(?:^|[\s;{}])(?:import|export)\s+(?!type[\s{])(?:[^'";]*?\bfrom\s*)?['"]([^'"]+)['"]/g
				),
				...text.matchAll(/\bimport\(\s*['"]([^'"]+)['"]\s*\)/g)
			].map((m) => m[1]!);
	const names = specifiers
		.filter((s) => /^(?:@[a-z0-9][\w.-]*\/)?[a-z0-9]/i.test(s) && !/^[a-z]+:/i.test(s))
		.map((s) =>
			s
				.split('/')
				.slice(0, s.startsWith('@') ? 2 : 1)
				.join('/')
		);
	return [...new Set(names)];
}

/**
 * The rows of every table in THIRD_PARTY.md that has a Licence column, leaving out the sections whose heading ends in
 * "(not shipped)", such as test data.
 */
export function thirdPartyRows(markdown: string): Row[] {
	const rows: Row[] = [];
	let columns: string[] | undefined;
	let shipped = true;
	for (const line of markdown.split(/\r?\n/)) {
		if (/^#{1,6}\s/.test(line)) shipped = !/\(not shipped\)\s*$/i.test(line);
		if (!shipped || !line.trimStart().startsWith('|')) {
			columns = undefined;
			continue;
		}
		const cells = line
			.trim()
			.replace(/^\||\|$/g, '')
			.split('|')
			.map((c) => c.trim());
		if (columns === undefined) {
			columns = cells.map((c) => c.toLowerCase());
			continue;
		}
		if (cells.every((c) => /^:?-+:?$/.test(c))) continue;
		const component = cells[columns.indexOf('component')] ?? '';
		const licence = cells[columns.indexOf('licence')];
		if (licence === undefined) continue;
		const author = cells[columns.indexOf('author')] ?? '';
		rows.push({ component, author, licence, names: [...component.matchAll(/`([^`]+)`/g)].map((m) => m[1]!) });
	}
	return rows;
}

/** The SPDX expression a THIRD_PARTY.md licence cell starts with, before any comment after a comma or bracket. */
export function rowLicence(cell: string): string {
	return cell.split(/[,;]|\s\(/)[0]!.trim();
}

/** What the licence check found wrong; empty when everything that ships is covered and allowed. */
export function check(input: {
	shipped: Shipped[];
	bundled: { name: string; version: string }[];
	staticFiles: string[];
	rows: Row[];
	codeLicences: string[];
	/** Packages that shipping UI source files import by name, and the UI's production dependencies. */
	imports?: { file: string; name: string }[];
	uiDependencies?: string[];
}): string[] {
	const problems: string[] = [];
	const code = new Set(input.codeLicences);
	const assets = new Set([...input.codeLicences, ...ASSET_LICENCES]);

	for (const row of input.rows) {
		if (isNonCommercialOrNoDerivatives(row.licence)) {
			problems.push(`THIRD_PARTY.md: ${row.component} is under a NonCommercial or NoDerivatives licence`);
		} else if (!spdxAllowed(rowLicence(row.licence), assets)) {
			problems.push(`THIRD_PARTY.md: ${row.component} has a licence that is not allowed: ${row.licence}`);
		}
	}

	const listed = (name: string) => input.rows.some((row) => row.names.includes(name));
	for (const p of input.shipped) {
		const what = `${p.ecosystem} ${p.name}@${p.version}`;
		if (p.licence !== undefined && isNonCommercialOrNoDerivatives(p.licence)) {
			problems.push(`${what} is under a NonCommercial or NoDerivatives licence: ${p.licence}`);
		} else if (p.licence === undefined) {
			if (!listed(p.name)) problems.push(`${what} declares no licence and THIRD_PARTY.md has no row for it`);
		} else if (!spdxAllowed(p.licence, p.ecosystem === 'npm' ? assets : code)) {
			problems.push(`${what} has a licence that is not allowed: ${p.licence}`);
		}
	}

	const npm = new Set(
		input.shipped.filter((p) => p.ecosystem === 'npm').map((p) => `${p.name}@${p.version}`)
	);
	for (const b of input.bundled) {
		if (!npm.has(`${b.name}@${b.version}`)) {
			problems.push(
				`npm ${b.name}@${b.version} is in the UI bundle but is not a production dependency of apps/ui; ` +
					'move it to "dependencies" so the SBOM and this check cover it'
			);
		}
	}

	const dependencies = new Set(input.uiDependencies ?? []);
	for (const { file, name } of input.imports ?? []) {
		if (!dependencies.has(name)) {
			problems.push(
				`${file} imports ${name}, which ships in the UI but is not in apps/ui "dependencies"; move it there ` +
					'so the SBOM and this check cover it'
			);
		}
	}

	const paths = input.rows.flatMap((row) => row.names.filter((n) => n.startsWith('apps/ui/static/')));
	for (const file of input.staticFiles) {
		if (!paths.some((path) => file === path || file.startsWith(`${path.replace(/\/$/, '')}/`))) {
			problems.push(`${file} ships with the app but no THIRD_PARTY.md row names it or its folder`);
		}
	}
	return problems;
}
