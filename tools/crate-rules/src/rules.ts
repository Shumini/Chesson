// Dependency rules between Chesson's Rust crates (NFR-MNT-01). The rules live in the root Cargo.toml under
// [workspace.metadata.crate-rules]; `cargo metadata` hands them over as JSON together with the resolved graph.

/** The parts of `cargo metadata --format-version 1` this check reads. */
export interface Metadata {
	packages: { id: string; name: string; manifest_path: string }[];
	workspace_members: string[];
	resolve: { nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[] } | null;
	metadata: { 'crate-rules'?: unknown } | null;
}

export interface CrateRule {
	/** Chesson crates this crate may depend on, as a normal, build or dev dependency. */
	mayUse: string[];
	/** A pure crate does no I/O: none of the `io` crates may be in its normal dependency tree. */
	pure: boolean;
}

export interface Rules {
	/** The one crate allowed to pull in the `shellOnly` crates. */
	shell: string;
	shellOnly: string[];
	io: string[];
	crates: Map<string, CrateRule>;
}

const isStringList = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => typeof x === 'string');

/** Reads and validates the rules table. Throws with every problem found. */
export function readRules(table: unknown): Rules {
	const problems: string[] = [];
	if (typeof table !== 'object' || table === null) {
		throw new Error('Cargo.toml has no [workspace.metadata.crate-rules] table');
	}
	const t = table as Record<string, unknown>;
	if (typeof t['shell'] !== 'string') problems.push('`shell` must be a crate name');
	if (!isStringList(t['shell-only'])) problems.push('`shell-only` must be a list of crate names');
	if (!isStringList(t['io'])) problems.push('`io` must be a list of crate names');
	const crates = new Map<string, CrateRule>();
	const table2 = t['crates'];
	if (typeof table2 !== 'object' || table2 === null) problems.push('`crates` must be a table of crate rules');
	else {
		for (const [name, value] of Object.entries(table2)) {
			const v = (value ?? {}) as Record<string, unknown>;
			const mayUse = v['may-use'];
			const pure = v['pure'] ?? false;
			if (!isStringList(mayUse)) problems.push(`crates.${name}: \`may-use\` must be a list of crate names`);
			if (typeof pure !== 'boolean') problems.push(`crates.${name}: \`pure\` must be true or false`);
			crates.set(name, { mayUse: isStringList(mayUse) ? mayUse : [], pure: pure === true });
		}
	}
	if (problems.length > 0)
		throw new Error(`Bad [workspace.metadata.crate-rules]:\n  - ${problems.join('\n  - ')}`);
	return {
		shell: t['shell'] as string,
		shellOnly: t['shell-only'] as string[],
		io: t['io'] as string[],
		crates
	};
}

/** Standard library modules a pure crate's library code may not use. */
const IO_MODULES = new Set(['fs', 'net', 'process', 'thread', 'env']);

/**
 * The console handles in `std::io`. The rest of `std::io` stays allowed: its traits (`Read`, `BufRead`, `Write`)
 * let a pure crate read from or write to whatever the caller passes in, such as a PGN file the shell opened (#30).
 */
const CONSOLE = new Set(['stdin', 'stdout', 'stderr']);

const RAW_STRING = /^b?r(#*)"/;
const CHAR_LITERAL = /^'(?:\\.[^']*|[^'\\\n])'/;

/**
 * Blanks out Rust comments (line, block and nested block), string literals (normal, byte and raw) and char
 * literals. Newlines stay, so an offset in the result is on the same line as in `text`.
 */
export function code(text: string): string {
	const out = [...text];
	const blank = (from: number, to: number) => {
		for (let k = from; k < Math.min(to, out.length); k++) if (out[k] !== '\n') out[k] = ' ';
	};
	let i = 0;
	while (i < text.length) {
		const rest = text.slice(i, i + 64);
		const raw = RAW_STRING.exec(rest);
		const char = CHAR_LITERAL.exec(rest);
		let end = i + 1;
		if (text.startsWith('//', i)) {
			const newline = text.indexOf('\n', i);
			end = newline === -1 ? text.length : newline;
		} else if (text.startsWith('/*', i)) {
			let depth = 0;
			end = i;
			do {
				if (text.startsWith('/*', end)) [depth, end] = [depth + 1, end + 2];
				else if (text.startsWith('*/', end)) [depth, end] = [depth - 1, end + 2];
				else end++;
			} while (depth > 0 && end < text.length);
		} else if (raw && !/[A-Za-z0-9_]/.test(text[i - 1] ?? ' ')) {
			const close = `"${raw[1]}`;
			const found = text.indexOf(close, i + raw[0].length);
			end = found === -1 ? text.length : found + close.length;
		} else if (text[i] === '"') {
			end = i + 1;
			while (end < text.length && text[end] !== '"') end += text[end] === '\\' ? 2 : 1;
			end++;
		} else if (char) {
			end = i + char[0].length;
		} else {
			i++;
			continue;
		}
		blank(i, end);
		i = end;
	}
	return out.join('');
}

const IDENTIFIER = /^(?:[A-Za-z_][A-Za-z0-9_]*|\*)/;

const skipSpace = (text: string, i: number) => {
	while (i < text.length && /\s/.test(text[i]!)) i++;
	return i;
};

/**
 * Reads the path or use tree that starts at `i`, such as `io::{self, Read}` or `{fmt, io::stdin}`, and returns each
 * full path it names (`self` dropped, so `io::{self, Read}` names `io` and `io::Read`) and where it ends.
 */
function useTree(text: string, i: number): { paths: string[][]; end: number } {
	i = skipSpace(text, i);
	if (text[i] === '{') {
		const paths: string[][] = [];
		i++;
		for (;;) {
			i = skipSpace(text, i);
			if (i >= text.length || text[i] === '}') return { paths, end: i + 1 };
			const item = useTree(text, i);
			paths.push(...item.paths);
			i = skipSpace(text, item.end);
			if (text[i] === ',') i++;
			else if (text[i] !== '}') return { paths, end: i };
		}
	}
	const segment = IDENTIFIER.exec(text.slice(i, i + 128))?.[0];
	if (segment === undefined) return { paths: [], end: i };
	const after = skipSpace(text, i + segment.length);
	if (!text.startsWith('::', after))
		return { paths: [segment === 'self' ? [] : [segment]], end: i + segment.length };
	const rest = useTree(text, after + 2);
	return { paths: rest.paths.map((path) => [segment, ...path]), end: rest.end };
}

/** Whether a path inside `std` is I/O that a pure crate may not do. */
const isIo = ([module, item]: string[]) =>
	IO_MODULES.has(module ?? '') || (module === 'io' && CONSOLE.has(item ?? ''));

/**
 * Places in a pure crate's `src/` that use an I/O module of the standard library or the console: `std::fs` and
 * the other `IO_MODULES`, and `std::io::stdin`, `stdout` and `stderr`, written out, inside a `use std::{...}` group,
 * or as `io::stdout` after `use std::io`. Comments and string literals do not count. Tests that need files belong
 * in the crate's `tests/` folder, which is not scanned.
 */
export function ioInSource(file: string, text: string): string[] {
	const stripped = code(text);
	const lines = text.split('\n');
	const lineOf = (offset: number) => stripped.slice(0, offset).split('\n').length;
	const hits = new Set<number>();
	for (const match of stripped.matchAll(/\bstd\s*::/g)) {
		if (useTree(stripped, match.index + match[0].length).paths.some(isIo)) hits.add(lineOf(match.index));
	}
	for (const match of stripped.matchAll(/\bio\s*::\s*(stdin|stdout|stderr)\b/g))
		hits.add(lineOf(match.index));
	return [...hits].sort((a, b) => a - b).map((line) => `${file}:${line}: ${lines[line - 1]!.trim()}`);
}

/** Every rule a workspace crate breaks, as readable sentences. */
export function check(meta: Metadata): string[] {
	const rules = readRules(meta.metadata?.['crate-rules']);
	if (!meta.resolve) throw new Error('cargo metadata returned no dependency graph (do not pass --no-deps)');
	const nameOf = new Map(meta.packages.map((p) => [p.id, p.name]));
	const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
	const members = new Map(meta.workspace_members.map((id) => [nameOf.get(id) ?? id, id]));
	const problems: string[] = [];

	for (const name of members.keys()) {
		if (!rules.crates.has(name))
			problems.push(`${name} has no entry in [workspace.metadata.crate-rules.crates]`);
	}
	for (const [name, rule] of rules.crates) {
		if (!members.has(name))
			problems.push(`[workspace.metadata.crate-rules.crates] names ${name}, which is not in the workspace`);
		for (const used of rule.mayUse) {
			if (!members.has(used)) problems.push(`${name} may use ${used}, which is not in the workspace`);
		}
	}
	if (!members.has(rules.shell)) problems.push(`the shell crate ${rules.shell} is not in the workspace`);

	const memberIds = new Set(members.values());

	/**
	 * The chain of crates from `start` to each crate in its tree.
	 * - `linked`: what the crate links, its normal dependencies all the way down.
	 * - `built`: everything compiled for it, its own normal, build and dev dependencies, then their normal and
	 *   build dependencies. Other Chesson crates are not entered: each is checked on its own.
	 */
	const tree = (start: string, edges: 'linked' | 'built'): Map<string, string[]> => {
		const paths = new Map<string, string[]>([[start, [nameOf.get(start) ?? start]]]);
		const queue = [start];
		for (let id = queue.shift(); id !== undefined; id = queue.shift()) {
			if (edges === 'built' && id !== start && memberIds.has(id)) continue;
			for (const dep of nodes.get(id)?.deps ?? []) {
				const kinds = dep.dep_kinds.map((k) => k.kind);
				const followed =
					kinds.includes(null) || (edges === 'built' && (id === start || kinds.includes('build')));
				if (!followed || paths.has(dep.pkg)) continue;
				paths.set(dep.pkg, [...paths.get(id)!, nameOf.get(dep.pkg) ?? dep.pkg]);
				queue.push(dep.pkg);
			}
		}
		return paths;
	};

	for (const [name, id] of members) {
		const rule = rules.crates.get(name);
		if (!rule) continue;
		for (const dep of nodes.get(id)?.deps ?? []) {
			const depName = nameOf.get(dep.pkg) ?? dep.pkg;
			if (members.has(depName) && depName !== name && !rule.mayUse.includes(depName)) {
				const kinds = dep.dep_kinds.map((k) => k.kind ?? 'normal').join(', ');
				problems.push(
					`${name} depends on ${depName} (${kinds}), but may use only: ${rule.mayUse.join(', ') || 'no Chesson crate'}`
				);
			}
		}
		// Shell-only crates are banned everywhere else, even as a build or dev dependency. I/O crates are banned
		// from what a pure crate links: its normal dependency tree.
		const banned: [Map<string, string[]>, string[], string][] = [];
		if (name !== rules.shell) banned.push([tree(id, 'built'), rules.shellOnly, 'only the shell may use it']);
		if (rule.pure) banned.push([tree(id, 'linked'), rules.io, `${name} is pure and does no I/O`]);
		for (const [paths, crates, why] of banned) {
			for (const [depId, path] of paths) {
				if (depId !== id && crates.includes(nameOf.get(depId) ?? '')) {
					problems.push(`${path.join(' -> ')}: ${why}`);
				}
			}
		}
	}
	return problems;
}
