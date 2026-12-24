// What crates.io and the npm registry say about a package's versions. The checks that use it are pure and tested;
// this file only fetches.
import { label, sparseIndexPath, type Pkg, type Published } from './release-age.ts';

const headers = { 'user-agent': 'chesson-release-age-check', accept: 'application/json' };
const documents = new Map<string, Promise<string>>();
/** One registry document per package name, fetched once. */
function document(url: string): Promise<string> {
	let doc = documents.get(url);
	if (!doc) {
		doc = fetch(url, { headers, signal: AbortSignal.timeout(60_000) }).then(async (res) => {
			if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
			return res.text();
		});
		documents.set(url, doc);
	}
	return doc;
}

interface IndexEntry {
	vers: string;
	yanked: boolean;
	pubtime?: string;
}

async function indexEntries(name: string): Promise<IndexEntry[]> {
	const lines = (await document(`https://index.crates.io/${sparseIndexPath(name)}`)).split('\n');
	return lines.filter(Boolean).map((line) => JSON.parse(line) as IndexEntry);
}

async function packument(name: string): Promise<Packument> {
	return JSON.parse(await document(`https://registry.npmjs.org/${name.replace('/', '%2f')}`)) as Packument;
}

interface Packument {
	time?: Record<string, string>;
	versions?: Record<string, unknown>;
}

/** Every version of a package that can be installed: not the yanked or unpublished ones. */
export async function availableVersions(registry: Pkg['registry'], name: string): Promise<string[]> {
	if (registry === 'npm') return Object.keys((await packument(name)).versions ?? {});
	return (await indexEntries(name)).filter((v) => !v.yanked).map((v) => v.vers);
}

/** When the registry says a version was published. */
export async function published(p: Pkg): Promise<Published> {
	let time: string | undefined;
	if (p.registry === 'crates.io') {
		time = (await indexEntries(p.name)).find((v) => v.vers === p.version)?.pubtime;
		if (!time) {
			// Index entries written before crates.io added `pubtime` lack it; the API has every version's date.
			const api = `https://crates.io/api/v1/crates/${encodeURIComponent(p.name)}/${encodeURIComponent(p.version)}`;
			time = (JSON.parse(await document(api)) as { version?: { created_at?: string } }).version?.created_at;
		}
	} else {
		time = (await packument(p.name)).time?.[p.version];
	}
	if (!time) throw new Error(`${p.registry} gives no publish time for ${label(p)}`);
	return { ...p, published: new Date(time) };
}

/** Does `work` for a few items at a time, to stay polite to the registries. The results are in the items' order. */
export async function inParallel<T, R>(
	items: T[],
	work: (item: T) => Promise<R>,
	parallel = 8
): Promise<R[]> {
	const out: R[] = [];
	let next = 0;
	const worker = async () => {
		while (next < items.length) {
			const i = next++;
			out[i] = await work(items[i]!);
		}
	};
	await Promise.all(Array.from({ length: Math.min(parallel, items.length) }, worker));
	return out;
}
