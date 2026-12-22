/** How evaluations and speeds are written. */

import type { LineDto, ScoreDto as Score } from '#lib/bindings.ts';
import { getLocale } from '#lib/paraglide/runtime.js';
import { m } from '#lib/paraglide/messages.js';

const signed = new Intl.NumberFormat(getLocale(), {
	minimumFractionDigits: 2,
	maximumFractionDigits: 2,
	signDisplay: 'exceptZero'
});
const tenths = new Intl.NumberFormat(getLocale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const whole = new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 0 });
const compact = new Intl.NumberFormat(getLocale(), { notation: 'compact', maximumSignificantDigits: 3 });

/** `+0.34`, or `+M3` for a mate. A plus is good for White. */
export function formatScore(score: Score): string {
	if (score.kind === 'cp') return signed.format(score.value / 100);
	const moves = Math.abs(score.value);
	return score.value > 0 ? m.engine_mate_white({ moves }) : m.engine_mate_black({ moves });
}

/** For the narrow bar beside the board, whose colours tell who is better: `0.3`, `12` or `M3`. */
export function shortScore(score: Score): string {
	const value = Math.abs(score.value);
	if (score.kind === 'mate') return m.engine_mate({ moves: value });
	return (value >= 995 ? whole : tenths).format(value / 100);
}

/** `1.24M`. */
export const formatSpeed = (perSecond: number): string => compact.format(perSecond);

/** What the evaluation bar shows. */
export interface Evaluation {
	score: Score;
	/** How likely White wins, from 0 to 100. */
	whitePercent: number;
}

export const evaluationOf = (lines: readonly LineDto[]): Evaluation | null => lines[0] ?? null;
