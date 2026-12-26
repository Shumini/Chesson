import { describe, expect, it } from 'vitest';
import release from '../stockfish.json' with { type: 'json' };
import { chooseArchive, hostTarget, sourceNote } from '../src/stockfish.ts';

describe('the Stockfish we carry', () => {
	it('has an archive with checksums for every target', () => {
		for (const target of Object.keys(release.targets)) {
			const choice = chooseArchive(release, target);
			expect(choice.sha256).toMatch(/^[0-9a-f]{64}$/);
			expect(choice.programSha256).toMatch(/^[0-9a-f]{64}$/);
			expect(choice.url).toBe(
				`https://github.com/official-stockfish/Stockfish/releases/download/${release.tag}/${choice.file}`
			);
		}
	});

	it('is there for every computer that the app is built on', () => {
		for (const [platform, arch] of [
			['win32', 'x64'],
			['win32', 'arm64'],
			['linux', 'x64'],
			['linux', 'arm64'],
			['darwin', 'arm64'],
			['darwin', 'x64']
		] as const) {
			expect(() => chooseArchive(release, hostTarget(platform, arch))).not.toThrow();
		}
		expect(() => hostTarget('aix', 'ppc64')).toThrow('no Stockfish');
		expect(() => chooseArchive(release, 'riscv64gc-unknown-linux-gnu')).toThrow('there is one for');
	});

	it('gets the name that Tauri looks for', () => {
		const names = (target: string) => chooseArchive(release, target).sidecars;
		expect(names('x86_64-pc-windows-msvc')).toEqual(['chesson-stockfish-x86_64-pc-windows-msvc.exe']);
		expect(names('aarch64-apple-darwin')).toEqual(['chesson-stockfish-aarch64-apple-darwin']);
		expect(names('universal-apple-darwin')).toEqual([
			'chesson-stockfish-x86_64-apple-darwin',
			'chesson-stockfish-aarch64-apple-darwin',
			'chesson-stockfish-universal-apple-darwin'
		]);
	});

	// Verifies: NFR-LEG-01
	it('says where its exact source is', () => {
		const note = sourceNote(release);
		expect(note).toContain(release.commit);
		expect(note).toContain(release.source);
	});
});
