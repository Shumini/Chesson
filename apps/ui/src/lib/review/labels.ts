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
	miss: m.label_miss(),
	blunder: m.label_blunder()
};

/** The classical signs that say the same as these seals, as PGN's numeric codes. */
export const GLYPH_OF: Readonly<Partial<Record<Label, number>>> = {
	brilliant: 3,
	great: 1,
	inaccuracy: 6,
	mistake: 2,
	miss: 2,
	blunder: 4
};

/** The kinds of moves where something better is worth pointing out, the worst last. */
export const LAPSES: readonly Label[] = ['inaccuracy', 'mistake', 'miss', 'blunder'];

export const isLapse = (label: Label): boolean => LAPSES.includes(label);

/** Those among them that can turn a game. */
export const isGrave = (label: Label): boolean => isLapse(label) && label !== 'inaccuracy';

/** The dots of these moves on the graph. */
export const LAPSE_FILLS: Readonly<Partial<Record<Label, string>>> = {
	inaccuracy: 'bg-move-inaccuracy',
	mistake: 'bg-move-mistake',
	miss: 'bg-move-miss',
	blunder: 'bg-move-blunder'
};
