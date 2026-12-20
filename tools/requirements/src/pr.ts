import { idsIn } from './ids.ts';

/** The template's guidance lives in HTML comments; only what the author wrote counts. */
const withoutComments = (text: string) => text.replace(/<!--[\s\S]*?-->/g, '');

export interface PrCheck {
	ids: string[];
	problems: string[];
}

/** The text under a `##` or `###` heading whose title starts with `title`, up to the next heading of that level or higher. */
export function section(body: string, title: string): string | undefined {
	const lines = body.replaceAll('\r\n', '\n').split('\n');
	const start = lines.findIndex((l) => new RegExp(`^#{2,3}\\s+${title}\\b`, 'i').test(l));
	if (start === -1) return undefined;
	const level = /^#+/.exec(lines[start]!)![0].length;
	const rest = lines.slice(start + 1);
	const end = rest.findIndex((l) => {
		const h = /^(#+)\s/.exec(l);
		return h !== null && h[1]!.length <= level;
	});
	return (end === -1 ? rest : rest.slice(0, end)).join('\n');
}

/**
 * A pull request must say which requirements it implements or affects, under a `## Requirements` heading
 * (the template in .github/pull_request_template.md). A change that touches none, such as a tooling fix,
 * says so on a line starting `None:` followed by the reason. When IDs are listed, the description also has
 * an `## Acceptance criteria` section saying which criteria the change covers.
 */
export function checkPullRequest(body: string): PrCheck {
	const requirements = section(body, 'Requirements');
	if (requirements === undefined) {
		return {
			ids: [],
			problems: ['The description has no "## Requirements" section (see .github/pull_request_template.md).']
		};
	}
	const written = withoutComments(requirements);
	const ids = idsIn(written);
	const problems: string[] = [];
	if (ids.length === 0) {
		const none = /^\s*(?:[-*]\s*)?None:\s*(\S.{9,})$/im.exec(written);
		if (!none) {
			problems.push(
				'The "Requirements" section lists no requirement IDs. List the IDs, or write "None: <why>".'
			);
		}
	} else {
		const acceptance = section(body, 'Acceptance criteria');
		if (acceptance === undefined || withoutComments(acceptance).trim() === '') {
			problems.push(
				'Requirement IDs are listed, but the "## Acceptance criteria" section is missing or empty.'
			);
		}
	}
	return { ids, problems };
}
