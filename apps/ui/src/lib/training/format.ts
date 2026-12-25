/** The words and numbers of a puzzle. */

import type { PuzzleResultDto_Serialize as Result } from '#lib/bindings.ts';
import { sideToMove } from '#lib/chess/fen.ts';
import { formatDate, formatPlayer } from '#lib/library/format.ts';
import type { Game } from '#lib/library/games.svelte.ts';
import { formatTime, listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';
import { explain } from '#lib/review/explain.ts';
import type { Label } from '#lib/review/labels.ts';
import type { Lesson } from './mistakes.svelte.ts';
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

/** What a finished puzzle from a pack was about: its rating and themes. */
export function aboutPuzzle({ puzzleRating: rating, themes }: Result): string {
	if (rating === null) return '';
	return themes.length > 0
		? m.training_about({ rating, themes: listed(themes.map(themeName)) })
		: m.training_about_without_themes({ rating });
}

/** `3:05`, as on a chess clock. */
export const clockText = (seconds: number): string =>
	`${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;

/** Which game of the player it was, by the opponent and the day. */
export function gameText({ white, black, mySide, playedOn }: Game): string {
	const opponent = formatPlayer(mySide === 'black' ? white : black);
	return playedOn
		? m.mistakes_game_on({ opponent, date: formatDate(playedOn) })
		: m.mistakes_game({ opponent });
}

const PLAYED: Partial<Record<Label, typeof m.mistakes_played>> = {
	mistake: m.mistakes_played_mistake,
	blunder: m.mistakes_played_blunder
};

/** What the player did in the game, and what was wrong with it. `write` says how a move stands in the sentence. */
export function lessonText(
	{ played, label, best, answer, explanation }: Lesson,
	write: (san: string) => string
): string {
	const what = (PLAYED[label] ?? m.mistakes_played)({ move: write(played) });
	return explanation ? `${what} ${explain(explanation, { best, answer }, write)}` : what;
}
