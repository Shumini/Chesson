/** The words and numbers of a puzzle. */

import type { PuzzleResultDto as Result } from '#lib/bindings.ts';
import { sideToMove } from '#lib/chess/fen.ts';
import { formatTime, listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import type { PuzzleMove } from './puzzle-board.svelte.ts';
import { themeName } from './themes.ts';

/** `+12` or `−12`. */
export const changeText = (change: number): string =>
	change < 0 ? m.training_change_down({ points: -change }) : m.training_change_up({ points: change });

/** The same as a sentence, with the new rating. */
export const spokenChange = (change: number, rating: number): string =>
	change < 0
		? m.training_change_spoken_down({ points: -change, rating })
		: m.training_change_spoken_up({ points: change, rating });

/** `14 seconds`, or from a minute on whole minutes. */
export const timeText = (seconds: number): string =>
	formatTime(seconds < 60 ? seconds : Math.round(seconds / 60) * 60);

/** The moves with their numbers, as in `26... Qd6` and `27. Rd8`. */
export function movesOf(start: string, moves: readonly PuzzleMove[]): string[] {
	return moves.map(({ san }, i) => {
		const before = moves[i - 1]?.fen ?? start;
		const number = before.split(' ')[5] ?? '1';
		if (sideToMove(before) === 'w') return `${number}. ${san}`;
		return i === 0 ? `${number}... ${san}` : san;
	});
}

/** What a finished puzzle was about: its rating and themes. */
export function aboutPuzzle({ puzzleRating: rating, themes }: Result): string {
	return themes.length > 0
		? m.training_about({ rating, themes: listed(themes.map(themeName)) })
		: m.training_about_without_themes({ rating });
}

/** `3:05`, as on a chess clock. */
export const clockText = (seconds: number): string =>
	`${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
