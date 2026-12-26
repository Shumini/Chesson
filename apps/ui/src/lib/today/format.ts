/** The words for the tasks of Today and the reasons behind them (FR-TOD-02). */

import type {
	DailyPuzzleDto_Serialize as DailyPuzzle,
	KeyMomentDto_Serialize as KeyMoment,
	LatestGameDto_Serialize as LatestGame,
	ReasonDto as Reason,
	TaskDto_Serialize as Task,
	TaskKindDto_Serialize as TaskKind,
	TodayDto_Serialize as Plan
} from '#lib/bindings.ts';
import { sideToMove } from '#lib/chess/fen.ts';
import { dateLocale, formatPlayer } from '#lib/library/format.ts';
import type { Game } from '#lib/library/games.svelte.ts';
import { formatTime } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Mode } from '#lib/training/mode.svelte.ts';
import { themeName } from '#lib/training/themes.ts';

export type { DailyPuzzle, KeyMoment, LatestGame, Plan, Reason, Task, TaskKind };

/** Who the player played against. */
export const opponentIn = ({ white, black, mySide }: Game): string =>
	formatPlayer(mySide === 'black' ? white : black);

/** How accurate the player was in a game, in whole percent. `null` until it is reviewed. */
export function accuracyIn({ mySide, whiteAccuracy, blackAccuracy }: Game): number | null {
	const accuracy = mySide === 'black' ? blackAccuracy : whiteAccuracy;
	return accuracy === null ? null : Math.round(accuracy);
}

/** How long a run takes at most, in seconds. */
const RUN_SECONDS = { threeMinutes: 180, fiveMinutes: 300 } as const;

/** What there is to do. */
export function taskTitle({ kind, amount: count }: Pick<Task, 'kind' | 'amount'>): string {
	switch (kind.kind) {
		case 'review':
			return kind.game
				? m.today_task_review({ opponent: opponentIn(kind.game) })
				: m.today_task_review_gone();
		case 'mistakes':
			return m.today_task_mistakes({ count });
		case 'puzzles':
			return m.today_task_puzzles({ count });
		case 'theme':
			return m.today_task_theme({ count, theme: themeName(kind.theme) });
		case 'rush':
			return kind.run === 'survival'
				? m.training_mode_rush()
				: m.today_task_rush({ time: formatTime(RUN_SECONDS[kind.run]) });
	}
}

/** Why it is in the plan, with the number that it was chosen by. */
export function reasonText(reason: Reason): string {
	switch (reason.kind) {
		case 'accuracy':
			return m.today_reason_accuracy({ percent: reason.percent });
		case 'length':
			return m.today_reason_length({ moves: reason.moves });
		case 'mistakes':
			return m.today_reason_mistakes({ solved: reason.solved, count: reason.of });
		case 'rating':
			return m.today_reason_rating({ rating: reason.points });
		case 'themeShare':
			return m.today_reason_theme_share({ percent: reason.percent, count: reason.attempts });
		case 'themeTried':
			return m.today_reason_theme_tried({ count: reason.attempts });
		case 'bestRush':
			return m.today_reason_best_rush({ score: reason.score });
		case 'firstRush':
			return m.today_reason_first_rush({ rating: reason.rating });
	}
}

/** What the task is done with on the Train screen. `null` for one that is on the Review screen. */
export function modeOf({ kind }: TaskKind): Mode | null {
	switch (kind) {
		case 'review':
			return null;
		case 'mistakes':
		case 'rush':
			return kind;
		case 'puzzles':
		case 'theme':
			return 'rated';
	}
}

const days = new Intl.DateTimeFormat(dateLocale, {
	weekday: 'long',
	day: 'numeric',
	month: 'long',
	timeZone: 'UTC'
});

/** `2026-12-21` as `Monday 21 December`. */
export const dayName = (day: string): string => days.format(new Date(`${day}T00:00:00Z`));

/** `22... Qd6`, from the position after the move. */
export function momentMove({ fen, played }: Pick<KeyMoment, 'fen' | 'played'>): string {
	const next = Number(fen.split(' ')[5]);
	return sideToMove(fen) === 'b' ? `${next}. ${played}` : `${next - 1}... ${played}`;
}
