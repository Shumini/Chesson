import { describe, expect, it } from 'vitest';
import {
	hasNews,
	inheritsWorkspaceVersion,
	jsonVersion,
	releaseProblems,
	tomlTableValue
} from '../src/release-version.ts';

const WORKSPACE = `[workspace]
resolver = "3"
members = ["crates/*", "apps/desktop"]

[workspace.package]
version = "0.2.0" # the app's version
edition = "2024"

[workspace.dependencies]
serde = { version = "1.0.230", features = ["derive"] }
`;

const APP_CRATE = `[package]
name = "chesson-desktop"
version.workspace = true
edition.workspace = true

[dependencies]
tauri = { version = "2.13.1" }
`;

const fields = (tauri?: string, cargo?: string, ui?: string) => [
	{ file: 'tauri.conf.json', version: tauri },
	{ file: 'Cargo.toml', version: cargo },
	{ file: 'package.json', version: ui }
];

describe('reading versions', () => {
	it('reads the version of one TOML table and not of another', () => {
		expect(tomlTableValue(WORKSPACE, 'workspace.package', 'version')).toBe('0.2.0');
		expect(tomlTableValue(WORKSPACE, 'workspace', 'version')).toBeUndefined();
		expect(tomlTableValue(WORKSPACE, 'workspace.dependencies', 'version')).toBeUndefined();
	});

	it('stops reading a table at the next header, an array of tables included', () => {
		const toml = '[package]\nname = "a"\n[[bin]]\nversion = "9.9.9"\n';
		expect(tomlTableValue(toml, 'package', 'version')).toBeUndefined();
	});

	it('reads Windows line endings', () => {
		expect(tomlTableValue(WORKSPACE.replaceAll('\n', '\r\n'), 'workspace.package', 'version')).toBe('0.2.0');
	});

	it('knows when a crate inherits the workspace version', () => {
		expect(inheritsWorkspaceVersion(APP_CRATE)).toBe(true);
		expect(inheritsWorkspaceVersion(APP_CRATE.replace('version.workspace = true', 'version = "0.3.0"'))).toBe(
			false
		);
		expect(inheritsWorkspaceVersion('[package]\nname = "a"\n')).toBe(false);
	});

	it('reads a JSON version only when it is a string', () => {
		expect(jsonVersion('{ "productName": "Chesson", "version": "0.2.0" }')).toBe('0.2.0');
		expect(jsonVersion('{ "version": 2 }')).toBeUndefined();
		expect(jsonVersion('{}')).toBeUndefined();
	});
});

// Verifies: FR-LIC-05
it('finds what is new in a version', () => {
	const news = "{ version: '0.2.0', changes: [m.news_0_2_0_speed()] }";
	expect(hasNews(news, '0.2.0')).toBe(true);
	expect(hasNews(news, '0.2.1')).toBe(false);
});

describe('release problems', () => {
	// Verifies: NFR-SEC-05
	it('accepts matching versions and the tag that names them', () => {
		expect(releaseProblems(fields('0.2.0', '0.2.0', '0.2.0'), 'v0.2.0')).toEqual([]);
		expect(releaseProblems(fields('10.0.12', '10.0.12', '10.0.12'), 'v10.0.12')).toEqual([]);
	});

	it('checks only the fields when there is no tag', () => {
		expect(releaseProblems(fields('0.2.0', '0.2.0', '0.2.0'))).toEqual([]);
	});

	// Verifies: NFR-SEC-05
	it('refuses a tag that names another version', () => {
		for (const tag of ['v0.2.1', '0.2.0', 'v0.2.0-rc.1', 'v0.2.0 ', 'release-0.2.0', 'V0.2.0']) {
			expect(releaseProblems(fields('0.2.0', '0.2.0', '0.2.0'), tag)).toEqual([
				`tag "${tag}" does not match the version: expected "v0.2.0"`
			]);
		}
	});

	it('refuses fields that disagree, naming each one', () => {
		expect(releaseProblems(fields('0.2.0', '0.1.0', '0.2.0'), 'v0.2.0')).toEqual([
			'the version fields disagree: tauri.conf.json 0.2.0, Cargo.toml 0.1.0, package.json 0.2.0'
		]);
	});

	it('refuses a missing or malformed version', () => {
		expect(releaseProblems(fields('0.2.0', undefined, '0.2.0'))).toContain('Cargo.toml has no version');
		for (const bad of ['0.2', '01.2.0', 'v0.2.0', '0.2.0.1', '']) {
			expect(releaseProblems(fields(bad, bad, bad))).toContain(
				`tauri.conf.json has version "${bad}", which is not a major.minor.patch version`
			);
		}
	});

	// Windows installers take only a number after the `-`, and Debian reads it as a package revision.
	it('refuses pre-release and build versions until the beta channel picks a scheme', () => {
		const why = 'which has a pre-release or build part; releases are major.minor.patch only for now';
		for (const pre of ['0.2.0-beta.1', '0.2.0-1', '0.2.0+build.5']) {
			expect(releaseProblems(fields(pre, pre, pre), `v${pre}`)).toEqual([
				`tauri.conf.json has version "${pre}", ${why}`,
				`Cargo.toml has version "${pre}", ${why}`,
				`package.json has version "${pre}", ${why}`
			]);
		}
	});
});
