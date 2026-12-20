import { describe, expect, it } from 'vitest';
import { check, ioInSource, readRules, type Metadata } from '../src/rules.ts';

type Kind = 'normal' | 'dev' | 'build';

/** A small workspace: `edges` maps a crate to its dependencies, written `name` or `name:dev`. */
function workspace(members: string[], edges: Record<string, string[]>, rules: unknown): Metadata {
	const names = new Set([
		...members,
		...Object.values(edges)
			.flat()
			.map((d) => d.split(':')[0]!)
	]);
	const id = (name: string) => `id-${name}`;
	return {
		packages: [...names].map((name) => ({ id: id(name), name, manifest_path: `/ws/${name}/Cargo.toml` })),
		workspace_members: members.map(id),
		resolve: {
			nodes: [...names].map((name) => ({
				id: id(name),
				deps: (edges[name] ?? []).map((d) => {
					const [dep, kind = 'normal'] = d.split(':') as [string, Kind?];
					return { pkg: id(dep), dep_kinds: [{ kind: kind === 'normal' ? null : kind }] };
				})
			}))
		},
		metadata: { 'crate-rules': rules }
	};
}

const RULES = {
	shell: 'desktop',
	'shell-only': ['tauri'],
	io: ['tokio', 'rusqlite'],
	crates: {
		core: { 'may-use': [], pure: true },
		analysis: { 'may-use': ['core'], pure: true },
		store: { 'may-use': ['core'] },
		desktop: { 'may-use': ['core', 'analysis', 'store'] }
	}
};
const MEMBERS = ['core', 'analysis', 'store', 'desktop'];
const GOOD = {
	core: ['shakmaty'],
	analysis: ['core', 'serde'],
	store: ['core', 'rusqlite'],
	desktop: ['core', 'analysis', 'store', 'tauri'],
	tauri: ['tokio']
};

// Verifies: NFR-MNT-01
describe('check', () => {
	it('passes a workspace that follows the rules', () => {
		expect(check(workspace(MEMBERS, GOOD, RULES))).toEqual([]);
	});

	it('fails a dependency on a Chesson crate that is not allowed, of any kind', () => {
		const ws = workspace(MEMBERS, { ...GOOD, core: ['store:dev'], store: ['core', 'desktop:build'] }, RULES);
		expect(check(ws)).toEqual([
			'core depends on store (dev), but may use only: no Chesson crate',
			'store depends on desktop (build), but may use only: core'
		]);
	});

	it('fails an I/O crate anywhere in a pure crate tree, naming the path', () => {
		const ws = workspace(MEMBERS, { ...GOOD, analysis: ['core', 'helper'], helper: ['tokio'] }, RULES);
		expect(check(ws)).toEqual(['analysis -> helper -> tokio: analysis is pure and does no I/O']);
	});

	it('ignores dev dependencies when looking for I/O crates', () => {
		expect(check(workspace(MEMBERS, { ...GOOD, core: ['shakmaty', 'tokio:dev'] }, RULES))).toEqual([]);
	});

	it('fails a shell-only crate outside the shell', () => {
		expect(check(workspace(MEMBERS, { ...GOOD, store: ['core', 'rusqlite', 'tauri'] }, RULES))).toEqual([
			'store -> tauri: only the shell may use it'
		]);
	});

	it('fails a shell-only crate outside the shell even as a build or dev dependency', () => {
		const rules = { ...RULES, 'shell-only': ['tauri', 'tauri-build'] };
		const edges = {
			...GOOD,
			core: ['shakmaty', 'tauri-build:build'],
			store: ['core', 'rusqlite', 'tauri:dev']
		};
		expect(check(workspace(MEMBERS, edges, rules))).toEqual([
			'core -> tauri-build: only the shell may use it',
			'store -> tauri: only the shell may use it'
		]);
	});

	it('fails a crate without rules and rules for a crate that does not exist', () => {
		const ws = workspace([...MEMBERS, 'sync'], GOOD, {
			...RULES,
			crates: { ...RULES.crates, gone: { 'may-use': ['nowhere'] } }
		});
		expect(check(ws)).toEqual([
			'sync has no entry in [workspace.metadata.crate-rules.crates]',
			'[workspace.metadata.crate-rules.crates] names gone, which is not in the workspace',
			'gone may use nowhere, which is not in the workspace'
		]);
	});
});

describe('readRules', () => {
	it('reads the table', () => {
		const rules = readRules(RULES);
		expect(rules.shell).toBe('desktop');
		expect(rules.crates.get('analysis')).toEqual({ mayUse: ['core'], pure: true });
		expect(rules.crates.get('store')).toEqual({ mayUse: ['core'], pure: false });
	});

	it('rejects a missing or malformed table with every problem', () => {
		expect(() => readRules(undefined)).toThrow('has no [workspace.metadata.crate-rules] table');
		expect(() =>
			readRules({ shell: 1, io: 'tokio', crates: { core: { 'may-use': 'x', pure: 'yes' } } })
		).toThrow(/shell.*\n.*shell-only.*\n.*io.*\n.*may-use.*\n.*pure/);
	});
});

// Verifies: NFR-MNT-01
describe('ioInSource', () => {
	it('finds I/O modules inside use groups, nested or across lines', () => {
		const text = [
			'use std::{fmt, io::{self, Read}, fs};',
			'use std::{',
			'    env,',
			'};',
			'use std::{fmt, io};'
		].join('\n');
		expect(ioInSource('a.rs', text)).toEqual([
			'a.rs:1: use std::{fmt, io::{self, Read}, fs};',
			'a.rs:2: use std::{'
		]);
	});

	it('does not let a string or comment hide code, nor count what they contain', () => {
		const text = [
			'let u = "http://x"; std::fs::read(p);',
			'let s = "std::fs::read";',
			"/* std::net::TcpStream /* nested */ */ let c = '\"';",
			'let r = r#"std::process"#; let l: &\'static str = "";',
			'let b = b"std::env"; // std::thread'
		].join('\n');
		expect(ioInSource('a.rs', text)).toEqual(['a.rs:1: let u = "http://x"; std::fs::read(p);']);
	});

	it('finds standard-library I/O and ignores comments', () => {
		const text = [
			'use std::fs::File;',
			'// std::process is not used here',
			'let t = std::thread::spawn(f);',
			'use std::fmt;'
		].join('\n');
		expect(ioInSource('src/lib.rs', text)).toEqual([
			'src/lib.rs:1: use std::fs::File;',
			'src/lib.rs:3: let t = std::thread::spawn(f);'
		]);
	});
});
