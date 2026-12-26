// The app's version is written in three files. A release is built from a tag, and the tag must name that version,
// so the installers, the SBOMs and the release all carry the same number (NFR-SEC-05).

/** Where a version is written, and what it says there. */
export interface VersionField {
	file: string;
	version: string | undefined;
}

/** A release version: `major.minor.patch`, with no pre-release part and no build metadata. */
const RELEASE_VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

/** The text of a key of one TOML table, such as `[workspace.package]`, or undefined when it has none. */
export function tomlTableValue(toml: string, table: string, key: string): string | undefined {
	let inTable = false;
	for (const raw of toml.split(/\r?\n/)) {
		const line = raw.trim();
		const header = /^\[([^[\]]+)\]\s*(#.*)?$/.exec(line);
		if (header) {
			inTable = header[1]?.trim() === table;
			continue;
		}
		if (line.startsWith('[')) inTable = false;
		if (!inTable) continue;
		const value = /^([\w-]+)\s*=\s*"([^"]*)"\s*(#.*)?$/.exec(line);
		if (value?.[1] === key) return value[2];
	}
	return undefined;
}

/** Whether a crate's manifest takes its version from the workspace (`version.workspace = true`). */
export function inheritsWorkspaceVersion(toml: string): boolean {
	return (
		tomlTableValue(toml, 'package', 'version') === undefined &&
		/^\s*version\.workspace\s*=\s*true\s*(#.*)?$/m.test(toml)
	);
}

/** The `version` of a JSON file, such as `package.json` or `tauri.conf.json`. */
export function jsonVersion(json: string): string | undefined {
	const version = (JSON.parse(json) as { version?: unknown }).version;
	return typeof version === 'string' ? version : undefined;
}

/** Whether the app can tell what is new in a version (FR-LIC-05). `news` is the text of the page's `news.ts`. */
export const hasNews = (news: string, version: string): boolean => news.includes(`version: '${version}'`);

/**
 * Why a version cannot be released. There are none such as `0.2.0-beta.1`, because Windows installers (MSI) take only
 * a number after the `-`, and Debian packages read the `-` as a package revision, which sorts `0.2.0-1` above `0.2.0`.
 * A beta is a plain version that only the beta channel offers (ADR 0036).
 */
function notRelease(version: string): string {
	return /^\d+\.\d+\.\d+[-+]/.test(version)
		? 'which has a pre-release or build part; releases are major.minor.patch, betas too'
		: 'which is not a major.minor.patch version';
}

/**
 * The problems that stop a release: a missing or malformed version, fields that disagree, and a tag that is not
 * `v` followed by the version. Without a tag, only the fields are checked. An empty list means the release may go on.
 */
export function releaseProblems(fields: VersionField[], tag?: string): string[] {
	const problems: string[] = [];
	for (const { file, version } of fields) {
		if (version === undefined) problems.push(`${file} has no version`);
		else if (!RELEASE_VERSION.test(version))
			problems.push(`${file} has version "${version}", ${notRelease(version)}`);
	}
	const versions = new Set(fields.map((field) => field.version).filter((v) => v !== undefined));
	if (versions.size > 1) {
		const list = fields.map(({ file, version }) => `${file} ${version ?? '(none)'}`).join(', ');
		problems.push(`the version fields disagree: ${list}`);
	}
	if (tag !== undefined && problems.length === 0) {
		const [version] = versions;
		if (tag !== `v${version}`)
			problems.push(`tag "${tag}" does not match the version: expected "v${version}"`);
	}
	return problems;
}
