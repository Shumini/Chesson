/** Changes of the analysis that tell the player what they did. */

import { toast } from 'svelte-sonner';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Color } from '#lib/chess/fen.ts';
import type { Game } from '#lib/library/games.svelte.ts';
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
function lossOf({ isBlank, moves }: Analyze, change: Change): string | null {
	switch (change.kind) {
		case 'delete':
			return m.analysis_deleted({ move: numbered(moves, moves.get(change.id)!) });
		case 'clear':
		case 'load':
		case 'open':
		case 'openReview':
		case 'openPuzzle':
			return isBlank ? null : m.analysis_loaded();
		default:
			return null;
	}
}

/** Changes the analysis, and returns whether it worked. What is lost can be undone for a while. */
export async function changeAnalysis(analyze: Analyze, change: Change): Promise<boolean> {
	let loss: string | null;
	let warning: string | undefined;
	try {
		// A game can be opened before the Analyze screen was: what was on it last time is lost then.
		if (!analyze.isLoaded) await analyze.load();
		loss = lossOf(analyze, change);
		const answer = await analyze.change(change);
		if (answer.kind === 'refused') {
			toast.error(m.analysis_refused(), { description: reasonOf(answer.reason) });
			return false;
		}
		if (answer.hasCutLines) warning = m.analysis_lines_cut();
	} catch (e) {
		toast.error(messageOf(e));
		return false;
	}
	// The next change is the one that an undo takes back.
	if (loss === null) {
		toast.dismiss(UNDO);
		if (warning) toast.info(warning);
	} else
		toast(loss, {
			id: UNDO,
			description: warning,
			duration: UNDO_MS,
			action: { label: m.common_undo(), onClick: () => void changeAnalysis(analyze, { kind: 'undo' }) }
		});
	return true;
}

type Opening = Extract<Change, { kind: 'open' | 'openReview' | 'openPuzzle' }>;

let opening = false;

/**
 * Opens something else on the board, seen from this side, and then goes to it if it isn't on screen yet. Until it is
 * there, the second press of a double click does nothing, or an undo would only go back to the same game.
 */
export async function openAnalysis(
	analyze: Analyze,
	change: Opening,
	orientation: Color,
	show?: () => Promise<void>
): Promise<void> {
	if (opening) return;
	opening = true;
	try {
		if (!(await changeAnalysis(analyze, change))) return;
		analyze.orientation = orientation;
		await show?.();
	} finally {
		opening = false;
	}
}

/** Opens a game of the library, seen from the player's side. */
export const openGame = (analyze: Analyze, { id, mySide }: Game, show?: () => Promise<void>): Promise<void> =>
	openAnalysis(analyze, { kind: 'open', game: id }, mySide === 'black' ? 'b' : 'w', show);
