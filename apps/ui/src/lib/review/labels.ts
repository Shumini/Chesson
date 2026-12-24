/** How the kinds of moves are named and marked (FR-UI-03). `docs/spec/scoring.md` says which move is of which kind. */

import type { LabelDto as Label } from '#lib/bindings.ts';
import { GLYPHS } from '#lib/analyze/move-rows.ts';
import { m } from '#lib/paraglide/messages.js';

export type { Label };

export const LABELS: Readonly<Record<Label, string>> = {
	brilliant: m.label_brilliant(),
	great: m.label_great(),
	best: m.label_best(),
	excellent: m.label_excellent(),
	good: m.label_good(),
	inaccuracy: m.label_inaccuracy(),
	mistake: m.label_mistake(),
	blunder: m.label_blunder()
};

/** What stands beside a move: its sign, and what it means. */
export interface Mark {
	label: Label;
	/** `??`. */
	sign: string;
	name: string;
}

/** The mark of a move. `null` for the kinds that have none. */
export function markOf({ label, glyph }: { label: Label; glyph: number | null }): Mark | null {
	const sign = glyph === null ? undefined : GLYPHS[glyph]?.sign;
	return sign === undefined ? null : { label, sign, name: LABELS[label] };
}

/** The kinds of moves where something better is worth pointing out, the worst last. */
export const LAPSES: readonly Label[] = ['inaccuracy', 'mistake', 'blunder'];

export const isLapse = (label: Label): boolean => LAPSES.includes(label);

/** The colours of the signs. Brilliant and Great share theirs with the kinds that have no sign. */
export const MARK_INKS: Readonly<Record<Label, string>> = {
	brilliant: 'text-move-excellent',
	great: 'text-move-good',
	best: 'text-move-best',
	excellent: 'text-move-excellent',
	good: 'text-move-good',
	inaccuracy: 'text-move-inaccuracy',
	mistake: 'text-move-mistake',
	blunder: 'text-move-blunder'
};

export const MARK_FILLS: Readonly<Record<Label, string>> = {
	brilliant: 'bg-move-excellent',
	great: 'bg-move-good',
	best: 'bg-move-best',
	excellent: 'bg-move-excellent',
	good: 'bg-move-good',
	inaccuracy: 'bg-move-inaccuracy',
	mistake: 'bg-move-mistake',
	blunder: 'bg-move-blunder'
};
