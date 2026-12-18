// Entry point for `pnpm req:check`, `pnpm req:check-pr` and `pnpm req:report`. See docs/requirements/README.md.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { checkPullRequest } from './pr.ts';
import { parseRegistry, type Registry } from './registry.ts';
import { findReferences, isScannedFile, type Reference } from './references.ts';
import { buildReport, traces } from './report.ts';
import { findTaggedTests, parseSpec, type Spec, type TaggedTest } from './trace.ts';

export const REQUIREMENTS_FILE = 'docs/requirements/requirements.md';
const CHANGELOG_FILE = 'docs/requirements/CHANGELOG.md';
const SPECS_DIR = 'docs/specs/';
const NOT_SPECS = new Set([`${SPECS_DIR}README.md`, `${SPECS_DIR}_template.md`]);

const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
const read = (path: string) => readFileSync(join(root, path), 'utf8');

/** Tracked files plus new files that are not ignored, so a local run sees work that is not committed yet. */
function repositoryFiles(): string[] {
	return execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
		cwd: root,
		encoding: 'utf8'
	})
		.split('\0')
		.filter((f) => f !== '' && isScannedFile(f));
}

interface Scan {
	registry: Registry;
	references: Reference[];
	tests: TaggedTest[];
	specs: Spec[];
}

function scan(): Scan {
	const registry = parseRegistry(read(REQUIREMENTS_FILE));
	const references: Reference[] = [];
	const tests: TaggedTest[] = [];
	const specs: Spec[] = [];
	for (const file of repositoryFiles()) {
		let text: string;
		try {
			text = read(file);
		} catch {
			continue; // deleted in the working tree but still in the index
		}
		references.push(...findReferences(file, text));
		tests.push(...findTaggedTests(file, text));
		if (file.startsWith(SPECS_DIR) && file.endsWith('.md') && !NOT_SPECS.has(file))
			specs.push(parseSpec(file, text));
	}
	return { registry, references, tests, specs };
}

/** Problems with cited IDs: unknown ones anywhere, and withdrawn ones outside the requirements and their change log. */
function referenceProblems(registry: Registry, references: Reference[]): string[] {
	const problems: string[] = [];
	for (const ref of references) {
		const req = registry.requirements.get(ref.id);
		if (!req)
			problems.push(`${ref.file}:${ref.line}: ${ref.id} is not a requirement in ${REQUIREMENTS_FILE}`);
		else if (req.withdrawn && ref.file !== REQUIREMENTS_FILE && ref.file !== CHANGELOG_FILE) {
			problems.push(`${ref.file}:${ref.line}: ${ref.id} is withdrawn`);
		}
	}
	return problems;
}

function fail(title: string, problems: string[]): never {
	console.error(`${title}\n${problems.map((p) => `  - ${p}`).join('\n')}`);
	process.exit(1);
}

function check() {
	const { registry, references, tests, specs } = scan();
	const problems = [
		...registry.problems.map((p) => `${REQUIREMENTS_FILE}: ${p}`),
		...referenceProblems(registry, references),
		...specs.flatMap((s) => s.problems)
	];
	if (problems.length > 0) fail(`Requirement check failed (${problems.length}):`, problems);
	const files = new Set(references.map((r) => r.file)).size;
	console.log(
		`Requirement check passed: ${registry.requirements.size} requirements, ${references.length} references in ${files} files, ` +
			`${tests.length} tagged tests, ${specs.length} specs.`
	);
}

function pullRequestBody(bodyFile: string | undefined): { body: string; author: string } | undefined {
	if (bodyFile) return { body: readFileSync(bodyFile, 'utf8'), author: '' };
	const eventPath = process.env['GITHUB_EVENT_PATH'];
	if (!eventPath)
		fail('No pull request to check:', ['pass --body-file <file>, or run in a pull_request workflow']);
	const event = JSON.parse(readFileSync(eventPath, 'utf8')) as {
		pull_request?: { body?: string | null; user?: { login?: string; type?: string } };
	};
	if (!event.pull_request) return undefined;
	const user = event.pull_request.user;
	return { body: event.pull_request.body ?? '', author: user?.type === 'Bot' ? `${user.login ?? ''}` : '' };
}

function checkPr(bodyFile: string | undefined) {
	const pr = pullRequestBody(bodyFile);
	if (!pr) {
		console.log('Not a pull request event; nothing to check.');
		return;
	}
	if (pr.author) {
		console.log(`Pull request opened by ${pr.author}; bot pull requests carry no requirement IDs.`);
		return;
	}
	const registry = parseRegistry(read(REQUIREMENTS_FILE));
	const result = checkPullRequest(pr.body);
	const problems = [...result.problems];
	for (const id of result.ids) {
		const req = registry.requirements.get(id);
		if (!req) problems.push(`${id} is not a requirement in ${REQUIREMENTS_FILE}`);
		else if (req.withdrawn) problems.push(`${id} is withdrawn`);
	}
	if (problems.length > 0)
		fail('The pull request description does not pass the requirement check:', problems);
	console.log(
		result.ids.length > 0
			? `Pull request cites ${result.ids.length === 1 ? '1 requirement' : `${result.ids.length} requirements`}: ${result.ids.join(', ')}.`
			: 'Pull request implements no requirement and says why.'
	);
}

function report(phase: number, out: string | undefined, failOnGaps: boolean) {
	const { registry, tests, specs } = scan();
	const result = buildReport(traces(registry, tests, specs), phase);
	if (out) writeFileSync(out, `${result.markdown}\n`, { flag: 'a' });
	else console.log(result.markdown);
	if (failOnGaps && result.gaps.length > 0) {
		fail(
			`${result.gaps.length} Must requirements up to phase ${phase} have no tagged test:`,
			result.gaps.map((r) => r.id)
		);
	}
}

const { positionals, values } = parseArgs({
	allowPositionals: true,
	options: {
		'body-file': { type: 'string' },
		phase: { type: 'string', default: '1' },
		out: { type: 'string' },
		'fail-on-gaps': { type: 'boolean', default: false }
	}
});

switch (positionals[0]) {
	case 'check':
		check();
		break;
	case 'check-pr':
		checkPr(values['body-file']);
		break;
	case 'report': {
		const phase = Number(values.phase);
		if (!Number.isInteger(phase) || phase < 0 || phase > 4) fail('Bad option:', ['--phase must be 0 to 4']);
		report(phase, values.out, values['fail-on-gaps']);
		break;
	}
	default:
		fail('Usage: node src/cli.ts <command>', [
			'check                 every cited requirement ID exists, specs list their requirements',
			'check-pr              the pull request description cites real requirement IDs (--body-file <file>)',
			'report                traceability report (--phase <0-4>, --out <file>, --fail-on-gaps)'
		]);
}
