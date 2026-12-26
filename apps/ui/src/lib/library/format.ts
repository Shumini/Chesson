/** How the games list writes the values of a game. */

import type {
	GameDto_Serialize as Game,
	GameSortDto as GameSort,
	OutcomeDto as Outcome,
	SideDto as Side,
	SpeedDto as Speed
} from '#lib/bindings.ts';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export const SPEEDS: Record<Speed, string> = {
	bullet: m.speed_bullet(),
	blitz: m.speed_blitz(),
	rapid: m.speed_rapid(),
	classical: m.speed_classical(),
	daily: m.speed_daily()
};

/** The results of a finished game, as in the PGN, and how they are shown. */
export const RESULTS: Record<string, string> = {
	'1-0': '1–0',
	'1/2-1/2': '½–½',
	'0-1': '0–1'
};

/** Who won, if anybody did. */
export const winnerOf = (result: string): Side | null =>
	result === '1-0' ? 'white' : result === '0-1' ? 'black' : null;

/** How a game ended for the player. */
export const OUTCOMES: Record<Outcome, string> = {
	won: m.games_won(),
	drawn: m.games_drawn(),
	lost: m.games_lost()
};

const whole = new Intl.NumberFormat(getLocale());

/** `1,240` */
export const formatCount = (count: number): string => whole.format(count);

/** What the list can be sorted by. */
export const SORTS: Record<GameSort, string> = {
	date: m.games_date(),
	white: m.games_white(),
	black: m.games_black(),
	result: m.games_result(),
	speed: m.games_speed(),
	opening: m.review_opening(),
	accuracy: m.review_accuracy()
};

/** What comes first in each order, for the two ways round. */
const ORDERS: Record<GameSort, { ascending: string; descending: string }> = {
	date: { ascending: m.games_oldest_first(), descending: m.games_newest_first() },
	white: { ascending: m.games_a_to_z(), descending: m.games_z_to_a() },
	black: { ascending: m.games_a_to_z(), descending: m.games_z_to_a() },
	result: { ascending: m.games_wins_first(), descending: m.games_losses_first() },
	speed: { ascending: m.games_fastest_first(), descending: m.games_slowest_first() },
	opening: { ascending: m.games_a_to_z(), descending: m.games_z_to_a() },
	accuracy: { ascending: m.games_lowest_first(), descending: m.games_highest_first() }
};

/** Results in a library without a game of the player, where nobody won or lost for them. */
const RESULTS_OF_OTHERS = {
	ascending: m.games_white_wins_first(),
	descending: m.games_black_wins_first()
};

/** What comes first in the list, such as "Newest first". `anyMine` tells whether a game in the library is the player's. */
export function formatOrder(sort: GameSort, ascending: boolean, anyMine: boolean): string {
	const order = sort === 'result' && !anyMine ? RESULTS_OF_OTHERS : ORDERS[sort];
	return ascending ? order.ascending : order.descending;
}

const SOURCES: Record<string, string> = {
	pgn: 'PGN',
	lichess: 'Lichess',
	chesscom: 'Chess.com',
	analysis: m.games_source_analysis()
};

type Names = Pick<Game, 'white' | 'black' | 'source'>;

/** A position or moves that the player saved from the Analyze screen, without names of players. */
export const isSavedAnalysis = ({ white, black, source }: Names): boolean =>
	source === 'analysis' && white === '?' && black === '?';

/** The name of a player in a PGN, where `?` stands for one that nobody knows. */
export const formatPlayer = (name: string): string => (name === '?' ? m.games_unknown_player() : name);

/** `Ann – Bob`, or what the game is if it has no players. */
export const formatPlayers = (game: Names): string =>
	isSavedAnalysis(game)
		? m.games_saved_analysis()
		: m.games_players({ white: formatPlayer(game.white), black: formatPlayer(game.black) });

/** Where the game came from. */
export const formatSource = (source: string): string => SOURCES[source] ?? source;

/** How dates are written. `1 Dec 2026` reads the same everywhere, unlike the American `Dec 1, 2026`. */
export const dateLocale = getLocale() === 'en' ? 'en-GB' : getLocale();
const dates = new Intl.DateTimeFormat(dateLocale, { dateStyle: 'medium', timeZone: 'UTC' });
const localDates = new Intl.DateTimeFormat(dateLocale, { dateStyle: 'medium' });

/** The day of a moment, where the player is. The moment is in Unix time in milliseconds. */
export const formatDay = (time: number): string => localDates.format(time);

const moments = new Intl.DateTimeFormat(dateLocale, { dateStyle: 'medium', timeStyle: 'short' });

/** A moment where the player is: `26 Dec 2026, 09:30`. It is in Unix time in milliseconds. */
export const formatMoment = (time: number): string => moments.format(time);

/** `2026-12-01` as `1 Dec 2026`. A day that doesn't exist, such as 31 February, stays as it is written. */
export function formatDate(day: string): string {
	const date = new Date(`${day}T00:00:00Z`);
	return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day) ? dates.format(date) : day;
}

/** The PGN's `TimeControl` as players write it: `180+2` is `3+2`, `1/86400` is `1 day`. Empty for anything else. */
export function formatTimeControl(timeControl: string): string {
	const daily = /^1\/(\d+)$/.exec(timeControl);
	if (daily) {
		const days = Number(daily[1]) / 86_400;
		return Number.isInteger(days) && days > 0 ? m.games_days({ days }) : '';
	}
	const clock = /^(\d+)(?:\+(\d+))?$/.exec(timeControl);
	if (!clock) return '';
	const seconds = Number(clock[1]);
	const fractions: Record<number, string> = { 15: '¼', 30: '½', 45: '¾' };
	const minutes = seconds % 60 === 0 ? String(seconds / 60) : seconds < 60 ? fractions[seconds] : undefined;
	return `${minutes ?? `${seconds}s`}+${Number(clock[2] ?? 0)}`;
}
