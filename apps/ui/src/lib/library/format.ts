/** How the games list writes the values of a game. */

import type { SideDto as Side, SpeedDto as Speed } from '#lib/bindings.ts';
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

/** What White and Black scored, for the results above. */
export const SCORES: Record<string, Record<Side, string>> = {
	'1-0': { white: '1', black: '0' },
	'1/2-1/2': { white: '½', black: '½' },
	'0-1': { white: '0', black: '1' }
};

export type Outcome = 'won' | 'lost' | 'drawn';

/** How the game ended for the player on this side. `null` if it has no result, or neither side is the player. */
export function outcomeFor(side: Side | null, result: string): Outcome | null {
	if (side === null || !(result in SCORES)) return null;
	if (result === '1/2-1/2') return 'drawn';
	return (result === '1-0') === (side === 'white') ? 'won' : 'lost';
}

const SOURCES: Record<string, string> = {
	pgn: 'PGN',
	lichess: 'Lichess',
	chesscom: 'Chess.com',
	analysis: m.games_source_analysis()
};

/** Where the game came from. */
export const formatSource = (source: string): string => SOURCES[source] ?? source;

// `1 Dec 2026` reads the same everywhere, unlike the American `Dec 1, 2026`.
const dates = new Intl.DateTimeFormat(getLocale() === 'en' ? 'en-GB' : getLocale(), {
	dateStyle: 'medium',
	timeZone: 'UTC'
});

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
