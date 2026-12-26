/** The words for the two reviews of a game, and for how long a deep one takes (FR-REV-10). */

import type { DeepChoiceDto as DeepChoice, EffortDto as Effort } from '#lib/bindings.ts';
import type { Job } from '#lib/jobs/format.ts';
import { m } from '#lib/paraglide/messages.js';

export type { DeepChoice, Effort };

/** A review that the player can choose: `null` is the quick one. `games` says how many of the chosen games get it. */
export type ReviewChoice = Omit<DeepChoice, 'effort'> & { effort: Effort | null; games?: number };

/** `Depth 22` or `3 seconds per position`. */
export function effortName({ kind, value }: Effort): string {
	return kind === 'depth' ? m.review_to_depth({ depth: value }) : m.review_for_seconds({ seconds: value });
}

/** `about 5 minutes`. Rounded, because it is an estimate. */
export function duration(seconds: number): string {
	const minutes = Math.round(seconds / 60);
	if (minutes < 1) return m.review_takes_less_than_a_minute();
	if (minutes < 90) return m.review_takes_minutes({ minutes });
	const hours = Math.round(minutes / 60);
	return hours < 48 ? m.review_takes_hours({ hours }) : m.review_takes_days({ days: Math.round(hours / 24) });
}

/** How far the deep review of a game is that the player asked for. `job` reviews the games in the background. */
export function deeperStatus(game: number, job: Job | undefined): string {
	if (job?.state.kind === 'paused') return m.review_deeper_paused();
	if (job?.state.kind === 'failed') return m.review_deeper_stopped();
	const now = job?.work.kind === 'review' ? job.work.now : null;
	return now?.game === game && now.pass === 'deep'
		? m.review_deeper_running({ percent: now.percent })
		: m.review_deeper_waiting();
}
