// Which Stockfish belongs to which system. No I/O here.

/** One download of a Stockfish release. */
export interface Archive {
	sha256: string;
	/** The engine's file name in the archive's `stockfish` folder. */
	program: string;
	programSha256: string;
}

/** `stockfish.json`: the release the installers carry. */
export interface Release {
	name: string;
	tag: string;
	commit: string;
	source: string;
	archives: Record<string, Archive>;
	/** The archive for each Rust target triple. */
	targets: Record<string, string>;
}

/** What to fetch for one target. */
export interface Choice extends Archive {
	file: string;
	url: string;
	/** What Tauri wants the program to be called: it finds the one for a target by this name. */
	sidecars: string[];
}

const HOSTS: Record<string, string> = {
	'win32 x64': 'x86_64-pc-windows-msvc',
	'win32 arm64': 'aarch64-pc-windows-msvc',
	'linux x64': 'x86_64-unknown-linux-gnu',
	'linux arm64': 'aarch64-unknown-linux-gnu',
	'darwin x64': 'x86_64-apple-darwin',
	'darwin arm64': 'aarch64-apple-darwin'
};

/** The Mac app for both kinds of processors. Tauri builds it once for each, and then puts the two together. */
const UNIVERSAL_MAC = 'universal-apple-darwin';

/** The Rust target of this computer, from Node's `process.platform` and `process.arch`. */
export function hostTarget(platform: string, arch: string): string {
	const target = HOSTS[`${platform} ${arch}`];
	if (target === undefined) throw new Error(`no Stockfish for ${platform} on ${arch}`);
	return target;
}

/** The download for a target. */
export function chooseArchive(release: Release, target: string): Choice {
	const file = release.targets[target];
	const archive = file === undefined ? undefined : release.archives[file];
	if (file === undefined || archive === undefined) {
		throw new Error(
			`no Stockfish for ${target}; there is one for ${Object.keys(release.targets).join(', ')}`
		);
	}
	const targets =
		target === UNIVERSAL_MAC ? ['x86_64-apple-darwin', 'aarch64-apple-darwin', UNIVERSAL_MAC] : [target];
	return {
		...archive,
		file,
		url: `https://github.com/official-stockfish/Stockfish/releases/download/${release.tag}/${file}`,
		sidecars: targets.map((name) => `chesson-stockfish-${name}${name.includes('windows') ? '.exe' : ''}`)
	};
}

/** The note beside Stockfish's licence in the app, which says where its source is (GPL-3.0, section 6). */
export function sourceNote(release: Release): string {
	return [
		`This app comes with ${release.name}, unchanged, as its developers published it.`,
		`It is free software under the GNU General Public License, version 3. See Copying.txt.`,
		`Its source, commit ${release.commit}, is at`,
		release.source,
		''
	].join('\n');
}
