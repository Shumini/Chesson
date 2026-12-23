/** How the kinds of moves are named (FR-UI-03); `Seal.svelte` draws them. `docs/spec/scoring.md` says which move is of which kind. */

import type { LabelDto as Label } from '#lib/bindings.ts';
import { m } from '#lib/paraglide/messages.js';

export type { Label };

export const LABELS: Readonly<Record<Label, string>> = {
	brilliant: m.label_brilliant(),
	great: m.label_great(),
	best: m.label_best(),
	excellent: m.label_excellent(),
	good: m.label_good(),
	book: m.label_book(),
	inaccuracy: m.label_inaccuracy(),
	mistake: m.label_mistake(),
	blunder: m.label_blunder()
};

/** The kinds of moves where something better is worth pointing out, the worst last. */
export const LAPSES: readonly Label[] = ['inaccuracy', 'mistake', 'blunder'];

export const isLapse = (label: Label): boolean => LAPSES.includes(label);

/** The dots of these moves on the graph. */
export const LAPSE_FILLS: Readonly<Partial<Record<Label, string>>> = {
	inaccuracy: 'bg-move-inaccuracy',
	mistake: 'bg-move-mistake',
	blunder: 'bg-move-blunder'
};
