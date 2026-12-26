// What ships with the app, read from cargo, pnpm and the built UI. The licence check (`licences-cli.ts`) and the list of
// licences in the app (`notices-cli.ts`) both start from this.
import { execFileSync, execSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
	bundledPackages,
	importedPackages,
	shippedCrates,
	shipsInUi,
	type Metadata,
	type Shipped
} from './licences.ts';

const BUFFER = 256 * 1024 * 1024;

export const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
export const read = (path: string) => readFileSync(join(root, path), 'utf8');

// pnpm is a `.cmd` shim on Windows, which only a shell can start. The command lines below are fixed text.
const pnpm = (command: string, stdout: 'pipe' | 'inherit' = 'pipe') =>
	execSync(`pnpm ${command}`, {
		cwd: root,
		encoding: 'utf8',
		maxBuffer: BUFFER,
		stdio: ['ignore', stdout, 'inherit']
	});

/** A shipped package, and where its files and its home page are. */
export interface Located extends Shipped {
	folder: string;
	source: string;
	authors: string[];
}

/** The desktop targets that a release has files for. */
export const DESKTOP_TARGETS = [
	'x86_64-unknown-linux-gnu',
	'aarch64-unknown-linux-gnu',
	'x86_64-pc-windows-msvc',
	'aarch64-pc-windows-msvc',
	'x86_64-apple-darwin',
	'aarch64-apple-darwin'
];

/** The crates the app links on a target, with default features (the dev-only bridge is not released). */
export function cratesFor(target: string): Located[] {
	if (target === 'universal-apple-darwin') {
		const both = DESKTOP_TARGETS.filter((name) => name.endsWith('apple-darwin')).flatMap(cratesFor);
		return [...new Map(both.map((crate) => [`${crate.name}@${crate.version}`, crate])).values()];
	}
	const args = ['metadata', '--format-version', '1', '--locked', '--filter-platform', target];
	const meta = JSON.parse(
		execFileSync('cargo', args, { cwd: root, encoding: 'utf8', maxBuffer: BUFFER })
	) as Metadata;
	const packages = new Map(meta.packages.map((p) => [`${p.name}@${p.version}`, p]));
	return shippedCrates(meta, 'chesson-desktop').map((crate) => {
		const { manifest_path, repository, authors } = packages.get(`${crate.name}@${crate.version}`)!;
		return {
			...crate,
			folder: join(manifest_path, '..'),
			source: repository ?? `https://crates.io/crates/${crate.name}`,
			authors
		};
	});
}

type Listing = Record<
	string,
	{ name: string; versions: string[]; paths: string[]; author?: string; homepage?: string }[]
>;

/** The UI's production dependencies, as pnpm reports their licences. */
export function npmPackages(): Located[] {
	const listing = JSON.parse(pnpm('licenses list --prod --json --filter @chesson/ui')) as Listing;
	return Object.entries(listing).flatMap(([licence, packages]) =>
		packages.flatMap((p) =>
			p.versions.map((version, at) => ({
				ecosystem: 'npm' as const,
				name: p.name,
				version,
				licence: licence === 'Unknown' ? undefined : licence,
				folder: p.paths[at]!,
				source: p.homepage ?? `https://www.npmjs.com/package/${p.name}`,
				authors: p.author ? [p.author] : []
			}))
		)
	);
}

/** The packages in the UI bundle: builds the UI with source maps and reads where its JavaScript comes from. */
export function packagesInBundle(): { name: string; version: string }[] {
	pnpm('--filter @chesson/ui exec vite build --sourcemap true --logLevel warn', 'inherit');
	const client = join(root, 'apps/ui/.svelte-kit/output/client');
	const sources = readdirSync(client, { recursive: true, encoding: 'utf8' })
		.filter((file) => file.endsWith('.map'))
		.flatMap(
			(file) => (JSON.parse(readFileSync(join(client, file), 'utf8')) as { sources?: string[] }).sources ?? []
		);
	const bundled = bundledPackages(sources);
	if (bundled.length === 0) throw new Error(`no npm package found in the source maps under ${client}`);
	return bundled;
}

/** The packages the shipping UI source imports by name, stylesheets included, which the source maps do not show. */
export function packagesImported(): { file: string; name: string }[] {
	const src = join(root, 'apps/ui/src');
	return readdirSync(src, { recursive: true, encoding: 'utf8' })
		.map((file) => file.split('\\').join('/'))
		.filter((file) => /\.(?:svelte|ts|js|css)$/.test(file) && shipsInUi(file))
		.flatMap((file) =>
			importedPackages(file, readFileSync(join(src, file), 'utf8')).map((name) => ({
				file: `apps/ui/src/${file}`,
				name
			}))
		);
}
