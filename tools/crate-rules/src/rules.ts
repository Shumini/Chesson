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

/** The first path segment of each top-level item of a use group's body, such as `fs::File, io::{self, Read}`. */
function groupHeads(body: string): string[] {
	const items: string[] = [];
	let depth = 0;
	let item = '';
	for (const ch of body) {
		if (ch === '{') depth++;
		if (ch === '}') depth--;
		if (ch === ',' && depth === 0) {
			items.push(item);
			item = '';
		} else item += ch;
	}
	items.push(item);
	return items.map((h) => h.split('::')[0]!.trim()).filter(Boolean);
}

/**
 * Places in a pure crate's `src/` that use an I/O module of the standard library, written as `std::fs` or inside
 * a `use std::{...}` group. Comments and string literals do not count. Tests that need files belong in the crate's
 * `tests/` folder, which is not scanned.
 */
export function ioInSource(file: string, text: string): string[] {
	const stripped = code(text);
	const lines = text.split('\n');
	const hits = new Set<number>();
	for (const match of stripped.matchAll(/\bstd\s*::\s*(\{|[A-Za-z_]+)/g)) {
		let heads = [match[1]!];
		if (match[1] === '{') {
			const start = match.index + match[0].length;
			let depth = 1;
			let end = start;
			for (; end < stripped.length && depth > 0; end++) {
				if (stripped[end] === '{') depth++;
				if (stripped[end] === '}') depth--;
			}
			heads = groupHeads(stripped.slice(start, end - 1));
		}
		if (heads.some((h) => IO_MODULES.has(h))) hits.add(stripped.slice(0, match.index).split('\n').length);
	}
	return [...hits].map((line) => `${file}:${line}: ${lines[line - 1]!.trim()}`);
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
