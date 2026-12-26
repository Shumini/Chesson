// `pnpm engine:fetch [--target <triple>]`: puts the Stockfish that the installers carry into apps/desktop/binaries,
// with its licence. Prints the path of the program. Does nothing when it is there already (ADR 0021).
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
	chmodSync,
	copyFileSync,
	createReadStream,
	existsSync,
	mkdirSync,
	mkdtempSync,
	rmSync,
	writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pipeline } from 'node:stream/promises';
import { parseArgs } from 'node:util';
import release from '../stockfish.json' with { type: 'json' };
import { chooseArchive, hostTarget, sourceNote, type Choice } from './stockfish.ts';

const TRIES = 3;

const { values } = parseArgs({ options: { target: { type: 'string' } } });
const choice = chooseArchive(release, values.target ?? hostTarget(process.platform, process.arch));
const folder = resolve(import.meta.dirname, '../../../apps/desktop/binaries');
const licences = join(folder, 'stockfish');
const programs = choice.sidecars.map((name) => join(folder, name));

async function sha256(path: string): Promise<string> {
	const hash = createHash('sha256');
	await pipeline(createReadStream(path), hash);
	return hash.digest('hex');
}

async function expect(path: string, wanted: string): Promise<void> {
	const found = await sha256(path);
	if (found !== wanted) throw new Error(`${path} has the checksum ${found}, not ${wanted}`);
}

async function download(url: string, path: string): Promise<void> {
	for (let attempt = 1; ; attempt += 1) {
		try {
			const response = await fetch(url);
			if (!response.ok) throw new Error(`${url} answered ${response.status}`);
			writeFileSync(path, Buffer.from(await response.arrayBuffer()));
			return;
		} catch (error) {
			if (attempt === TRIES) throw error;
			console.error(`${String(error)}; trying again`);
		}
	}
}

/** Unpacks the program and its licence. Windows' own tar reads zip files too; the one that comes with Git doesn't. */
function unpack({ program }: Choice, archive: string, into: string): void {
	const tar =
		process.platform === 'win32'
			? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe')
			: 'tar';
	const wanted = [program, 'Copying.txt', 'AUTHORS'].map((name) => `stockfish/${name}`);
	execFileSync(tar, ['-xf', archive, '-C', into, ...wanted], { stdio: ['ignore', 'ignore', 'inherit'] });
}

let isThere = existsSync(join(licences, 'SOURCE.txt'));
for (const program of programs) {
	isThere &&= existsSync(program) && (await sha256(program)) === choice.programSha256;
}
if (!isThere) {
	const work = mkdtempSync(join(tmpdir(), 'chesson-engine-'));
	try {
		const archive = join(work, choice.file);
		console.error(`fetching ${release.name} from ${choice.url}`);
		await download(choice.url, archive);
		await expect(archive, choice.sha256);
		unpack(choice, archive, work);
		const unpacked = join(work, 'stockfish');
		await expect(join(unpacked, choice.program), choice.programSha256);
		mkdirSync(licences, { recursive: true });
		for (const program of programs) {
			copyFileSync(join(unpacked, choice.program), program);
			chmodSync(program, 0o755);
		}
		for (const name of ['Copying.txt', 'AUTHORS']) copyFileSync(join(unpacked, name), join(licences, name));
		writeFileSync(join(licences, 'SOURCE.txt'), sourceNote(release));
	} finally {
		rmSync(work, { recursive: true, force: true });
	}
}
console.log(programs.join('\n'));
