// `pnpm crates:check`: fails when a Rust crate breaks the dependency rules in the root Cargo.toml (NFR-MNT-01).
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { check, ioInSource, readRules, type Metadata } from './rules.ts';

// --all-features so optional dependencies, such as the dev-only inspection bridge, are checked too.
const json = execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--all-features'], {
	encoding: 'utf8',
	maxBuffer: 256 * 1024 * 1024
});
const meta = JSON.parse(json) as Metadata & { workspace_root: string };
const problems = check(meta);

// Pure crates: no standard-library I/O in library code either.
const rules = readRules(meta.metadata?.['crate-rules']);
for (const pkg of meta.packages.filter((p) => meta.workspace_members.includes(p.id))) {
	if (!rules.crates.get(pkg.name)?.pure) continue;
	const src = join(dirname(pkg.manifest_path), 'src');
	for (const entry of readdirSync(src, { recursive: true, encoding: 'utf8' })) {
		if (!entry.endsWith('.rs')) continue;
		const file = join(src, entry);
		for (const hit of ioInSource(relative(meta.workspace_root, file), readFileSync(file, 'utf8'))) {
			problems.push(`${hit}: ${pkg.name} is pure and does no I/O`);
		}
	}
}

if (problems.length > 0) {
	console.error(`Crate dependency rules broken (${problems.length}):\n  - ${problems.join('\n  - ')}`);
	console.error('The rules are in [workspace.metadata.crate-rules] in Cargo.toml; ADR 0001 explains them.');
	process.exit(1);
}
console.log('Crate dependency rules hold.');
