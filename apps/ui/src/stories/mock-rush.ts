/** Stands in for Rust behind a puzzle rush. Every puzzle of a run is the same one, a little harder each time. */

import type { Puzzle } from '#lib/training/puzzle-board.svelte.ts';
import type { Kind, Run, State } from '#lib/training/rush.svelte.ts';
import { LINE, START, WRONG } from './puzzle.ts';

export interface RushMock {
	bests?: [number | null, number | null, number | null];
	/** A run that goes on, or is over: how its puzzles went. */
	run?: { kind: Kind; went: readonly boolean[]; end?: Run['end'] } | undefined;
	/** How long a run takes. */
	milliseconds?: number;
}

const KINDS: Kind[] = ['threeMinutes', 'fiveMinutes', 'survival'];
const LIMITS = { threeMinutes: 180_000, fiveMinutes: 300_000, survival: null };

export function mockRush({ bests = [12, null, 21], run: given, milliseconds }: RushMock = {}) {
	const scores = [...bests];
	let run: { kind: Kind; went: readonly boolean[]; end: Run['end']; began: number | null } | null = null;
	/** The best score of its kind before the run. */
	let before = 0;
	let moves = LINE.slice(0, 1);
	let number = 0;
	const begin = (kind: Kind, went: readonly boolean[] = [], end: Run['end'] = null) => {
		run = { kind, went, end, began: went.length > 0 ? performance.now() : null };
		before = scores[KINDS.indexOf(kind)] ?? 0;
		number += 1000;
		moves = LINE.slice(0, 1);
	};
	if (given) begin(given.kind, given.went, given.end);

	const solved = () => run!.went.filter(Boolean).length;
	const left = (): number | null => {
		const limit = LIMITS[run!.kind] && (milliseconds ?? LIMITS[run!.kind]);
		if (limit === null) return null;
		return Math.max(Math.round(limit - (run!.began === null ? 0 : performance.now() - run!.began)), 0);
	};
	const finished = (i: number, stage: Puzzle['stage'], shown = LINE): Puzzle => ({
		number: number + i,
		start: START,
		moves: shown,
		stage,
		result: {
			solved: run!.went[i]!,
			change: null,
			seconds: 9,
			puzzleRating: 600 + 40 * i,
			themes: ['crushing', 'hangingPiece', 'long', 'middlegame']
		}
	});

	function play(move: string): void {
		run!.began ??= performance.now();
		const right = LINE[moves.length]!;
		const isRight = [right.uci, right.san].includes(move);
		if (isRight && moves.length + 1 < LINE.length) {
			moves = LINE.slice(0, moves.length + 2);
			return;
		}
		run!.went = [...run!.went, isRight];
		moves = LINE.slice(0, 1);
		if (run!.went.filter((went) => !went).length === 3) run!.end = 'missed';
	}

	function state(): Omit<State, 'hasPuzzles'> {
		if (run && left() === 0) run.end ??= 'timeUp';
		if (run?.end) scores[KINDS.indexOf(run.kind)] = Math.max(before, solved());
		const all = KINDS.map((kind, i) => ({ kind, best: scores[i] ?? null }));
		if (!run) return { bests: all, run: null };
		const count = run.went.length;
		const wrong: Puzzle['stage'] = { kind: 'wrong', played: WRONG };
		return {
			bests: all,
			run: {
				kind: run.kind,
				solved: solved(),
				missed: count - solved(),
				millisecondsLeft: left(),
				isRunning: run.began !== null && run.end === null,
				end: run.end,
				isBest: solved() > before,
				puzzle: run.end
					? null
					: {
							number: number + count,
							start: START,
							moves,
							stage: { kind: 'solving', hint: null },
							result: null
						},
				last:
					count === 0
						? null
						: run.went.at(-1)
							? finished(count - 1, { kind: 'solved' })
							: finished(count - 1, wrong, LINE.slice(0, 1)),
				done: run.end
					? run.went.map((went, i) => finished(i, went ? { kind: 'solved' } : { kind: 'shown' }))
					: []
			}
		};
	}

	return (command: string, args: Record<string, unknown>): Omit<State, 'hasPuzzles'> => {
		if (command === 'start_rush') begin(args['kind'] as Kind);
		if (command === 'play_in_rush' && !run!.end && args['number'] === number + run!.went.length)
			play(args['uciOrSan'] as string);
		if (command === 'stop_rush') run!.end ??= 'stopped';
		return state();
	};
}
