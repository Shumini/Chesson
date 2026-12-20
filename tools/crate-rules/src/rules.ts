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
const IO_MODULES = /\bstd::(fs|net|process|thread|env)\b/;

/**
 * Lines in a pure crate's `src/` that use an I/O module of the standard library. Tests that need files belong in
 * the crate's `tests/` folder, which is not scanned.
 */
export function ioInSource(file: string, text: string): string[] {
	return text
		.split('\n')
		.flatMap((line, i) =>
			IO_MODULES.test(line.replace(/\/\/.*$/, '')) ? [`${file}:${i + 1}: ${line.trim()}`] : []
		);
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

	/** The chain of crates from `start` to each crate in its normal dependency tree. */
	const normalTree = (start: string): Map<string, string[]> => {
		const paths = new Map<string, string[]>([[start, [nameOf.get(start) ?? start]]]);
		const queue = [start];
		for (let id = queue.shift(); id !== undefined; id = queue.shift()) {
			for (const dep of nodes.get(id)?.deps ?? []) {
				if (!dep.dep_kinds.some((k) => k.kind === null) || paths.has(dep.pkg)) continue;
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
		const tree = normalTree(id);
		const banned = [
			...(name === rules.shell ? [] : rules.shellOnly.map((c) => [c, 'only the shell may use it'] as const)),
			...(rule.pure ? rules.io.map((c) => [c, `${name} is pure and does no I/O`] as const) : [])
		];
		for (const [crate, why] of banned) {
			for (const [depId, path] of tree) {
				if (depId !== id && nameOf.get(depId) === crate) problems.push(`${path.join(' -> ')}: ${why}`);
			}
		}
	}
	return problems;
}
