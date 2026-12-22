/** Changes of the analysis that tell the player what they did. */

import { toast } from 'svelte-sonner';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Analyze, Change, Refusal } from './analyze.svelte.ts';
import { numbered } from './move-rows.ts';
import { problemText } from './setup.svelte.ts';

/** How long the message offers to undo it (FR-APP-14). */
const UNDO_MS = 10_000;
const UNDO = 'analysis-undo';

function reasonOf(refusal: Refusal): string {
	switch (refusal.kind) {
		case 'illegal':
			return refusal.problems.map(problemText).join(' ');
		case 'severalGames':
			return m.analysis_refused_several();
		case 'unreadable':
			return refusal.message;
	}
}

/** What this change takes away, if anything. */
function lossOf({ study, moves }: Analyze, change: Change): string | null {
	switch (change.kind) {
		case 'delete':
			return m.analysis_deleted({ move: numbered(moves, moves.get(change.id)!) });
		case 'clear':
		case 'load':
		case 'open':
			return study.moves.length > 1 ? m.analysis_loaded() : null;
		default:
			return null;
	}
}

/** Changes the analysis, and returns whether it worked. What is lost can be undone for a while. */
export async function changeAnalysis(analyze: Analyze, change: Change): Promise<boolean> {
	const loss = lossOf(analyze, change);
	try {
		const refusal = await analyze.change(change);
		if (refusal) {
			toast.error(m.analysis_refused(), { description: reasonOf(refusal) });
			return false;
		}
	} catch (e) {
		toast.error(messageOf(e));
		return false;
	}
	// The next change is the one that an undo takes back.
	if (loss === null) toast.dismiss(UNDO);
	else
		toast(loss, {
			id: UNDO,
			duration: UNDO_MS,
			action: { label: m.common_undo(), onClick: () => void changeAnalysis(analyze, { kind: 'undo' }) }
		});
	return true;
}
