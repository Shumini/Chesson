/** Updates of a player who uses the beta. */

import type { UpdateState } from '#lib/updates/updates.svelte.ts';

/** This version is the newest one. */
export const UPDATES: UpdateState = {
	isPossible: true,
	needsPermission: false,
	automatic: true,
	channel: 'beta',
	stage: { kind: 'newest' },
	lookedAt: new Date(2026, 11, 26, 9, 30).getTime(),
	problem: null,
	failed: null,
	newsSince: null
};
