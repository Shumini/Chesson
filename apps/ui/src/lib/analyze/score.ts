/** How evaluations and speeds are written. */

import type { LineDto, ScoreDto as Score, StudyMoveDto } from '#lib/bindings.ts';
import { sideToMove } from '#lib/chess/fen.ts';
import { RESULTS } from '#lib/library/format.ts';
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

/** The same for a position that can be the last one. A mate in 0 doesn't say who has won, so the result stands there. */
export function formatPosition({ score, whitePercent }: { score: Score; whitePercent: number }): string {
	if (score.kind === 'mate' && score.value === 0) return RESULTS[whitePercent > 50 ? '1-0' : '0-1'];
	return formatScore(score);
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
	/** How likely White wins, from 0 to 100. */
	whitePercent: number;
	/** In words for a screen reader, and short for the bar. */
	text: string;
	short: string;
}

/** What the best line says. */
export function evaluationOf([best]: readonly LineDto[]): Evaluation | null {
	if (!best) return null;
	return {
		whitePercent: best.whitePercent,
		text: formatScore(best.score),
		short: shortScore(best.score)
	};
}

/** What the end of the game says, or `null` while it goes on. */
export function outcomeOf({ status, fen }: Pick<StudyMoveDto, 'status' | 'fen'>): Evaluation | null {
	if (status === 'ongoing') return null;
	const result = status !== 'checkmate' ? '1/2-1/2' : sideToMove(fen) === 'b' ? '1-0' : '0-1';
	const whitePercent = { '1-0': 100, '0-1': 0, '1/2-1/2': 50 }[result];
	return { whitePercent, text: RESULTS[result], short: whitePercent === 50 ? '½' : RESULTS[result] };
}
