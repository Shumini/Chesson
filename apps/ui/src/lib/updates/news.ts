/**
 * What is new in each version, for the player (FR-LIC-05). A release needs an entry here for its version
 * (`pnpm release:version`). The newest is first.
 */

import { m } from '#lib/paraglide/messages.js';

export interface News {
	version: string;
	/** A sentence for each change that a player notices. */
	changes: string[];
}

export const allNews: readonly News[] = [
	{
		version: '0.1.0',
		changes: [
			m.news_0_1_0_library(),
			m.news_0_1_0_review(),
			m.news_0_1_0_training(),
			m.news_0_1_0_today(),
			m.news_0_1_0_yours()
		]
	}
];

/** Whether the first of two versions, such as `0.10.0` and `0.9.1`, came later. */
export function isNewer(a: string, b: string): boolean {
	const [first, second] = [a, b].map((version) => version.split('.').map(Number));
	for (const [at, number] of (first ?? []).entries()) {
		const other = second?.[at] ?? 0;
		if (number !== other) return number > other;
	}
	return false;
}

/** What is new since this version. An update can skip some. */
export const newsSince = (version: string, news = allNews): News[] =>
	news.filter((entry) => isNewer(entry.version, version));
