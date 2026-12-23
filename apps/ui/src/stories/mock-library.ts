/** Stands in for the library of games in Rust: filters, counts and pages the games that a story makes up. */

import type {
	GameDto_Serialize as Game,
	GamePageDto_Serialize as GamePage,
	GameQueryDto_Serialize as GameQuery
} from '#lib/bindings.ts';

const SPEEDS = ['bullet', 'blitz', 'rapid', 'classical', 'daily'] as const;

/** Reads a library with these games. It keeps their order, or turns it round if the list isn't newest first. */
export function mockLibrary(games: Game[]): (query: GameQuery) => Promise<GamePage> {
	return async ({ player, speed, pace, outcome, ascending, offset, limit }) => {
		const name = player.trim().toLowerCase();
		const isNamed = (game: Game) => `${game.white}\n${game.black}`.toLowerCase().includes(name);
		const isTimed = (game: Game) =>
			(speed === null || game.speed === speed) && (pace === null || game.timeControl === pace);
		const hasEnded = (game: Game) => outcome === null || game.outcome === outcome;
		const inTime = games.filter((game) => isNamed(game) && isTimed(game));
		const found = inTime.filter(hasEnded);
		const ended = (as: Game['outcome']) => inTime.filter((game) => game.outcome === as).length;
		const left = games.filter((game) => isNamed(game) && hasEnded(game));
		const times = SPEEDS.filter((speed) => games.some((game) => game.speed === speed)).map((speed) => {
			const tags = games.filter((game) => game.speed === speed).map((game) => game.timeControl ?? '-');
			return {
				speed,
				games: left.filter((game) => game.speed === speed).length,
				// Times with stages have none of their own.
				paces: [...new Set(tags)]
					.filter((tag) => /^[\d+]+$|^1\//.test(tag))
					.map((pace) => ({ pace, games: left.filter((game) => game.timeControl === pace).length }))
			};
		});
		return {
			total: found.length,
			games: (ascending ? found.toReversed() : found).slice(offset, offset + limit),
			counts: {
				library: games.length,
				anyMine: games.some((game) => game.mySide !== null),
				outcomes: { all: inTime.length, won: ended('won'), drawn: ended('drawn'), lost: ended('lost') },
				times: { all: left.length, speeds: times }
			}
		};
	};
}
