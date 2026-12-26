/** Stands in for Rust behind the Today screen: a plan, the task that the player is at, and their latest game. */

import type { Channel } from '@tauri-apps/api/core';
import type { PlanSettingsDto } from '#lib/bindings.ts';
import type { Report } from '#lib/review/review.svelte.ts';
import type { DailyPuzzle, LatestGame, Plan, Task } from '#lib/today/format.ts';
import { GAME, GAME_STUDY, REVIEW } from './reviewed-game.ts';

const task = (id: number, kind: Task['kind'], more: Partial<Task>): Task => ({
	id,
	kind,
	amount: 10,
	done: 0,
	minutes: 10,
	isFinished: false,
	needsPuzzles: false,
	reason: null,
	solved: 0,
	seconds: 0,
	ratingChange: null,
	...more
});

const REVIEW_TASK = task(
	1,
	{ kind: 'review', game: GAME },
	{ amount: 1, reason: { kind: 'accuracy', percent: 80 } }
);
const MISTAKES_TASK = task(2, { kind: 'mistakes' }, { reason: { kind: 'mistakes', solved: 3, of: 15 } });
export const PUZZLES_TASK = task(
	3,
	{ kind: 'puzzles' },
	{ reason: { kind: 'rating', points: 1676 }, ratingChange: 0 }
);
export const THEME_TASK = task(
	4,
	{ kind: 'theme', theme: 'fork' },
	{ reason: { kind: 'themeShare', percent: 40, attempts: 25 }, ratingChange: 0 }
);
const RUSH_TASK = task(
	5,
	{ kind: 'rush', run: 'fiveMinutes' },
	{ amount: 1, minutes: 5, reason: { kind: 'bestRush', score: 14 } }
);

export const DAILY: DailyPuzzle = {
	fen: 'r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2b1/PqP3PP/7K w - - 0 25',
	uci: 'f2g3',
	solved: null
};

export const plan = (tasks: Task[], more: Partial<Plan> = {}): Plan => ({
	day: '2026-12-21',
	endsAt: Date.now() + 8 * 60 * 60 * 1000,
	minutes: 30,
	tasks,
	isPlayerUnknown: false,
	canReplace: true,
	daysDone: 12,
	daily: DAILY,
	...more
});

const finished = (task: Task, more: Partial<Task> = {}): Task => ({
	...task,
	done: task.amount,
	isFinished: true,
	seconds: 540,
	...more
});

/** A player with games. */
export const PLAN = plan([REVIEW_TASK, MISTAKES_TASK, PUZZLES_TASK]);
/** They have reviewed their game, and left the mistakes midway. */
export const BEGUN = plan([
	finished(REVIEW_TASK),
	{ ...MISTAKES_TASK, done: 6, solved: 5, seconds: 312 },
	PUZZLES_TASK
]);
export const DONE = plan([
	finished(REVIEW_TASK),
	finished(MISTAKES_TASK, { solved: 8 }),
	finished(PUZZLES_TASK, { solved: 7, ratingChange: 23 })
]);
/** Somebody new, who has no games here. */
export const FIRST = plan(
	[
		PUZZLES_TASK,
		{ ...THEME_TASK, reason: { kind: 'themeTried', attempts: 0 } },
		{ ...RUSH_TASK, reason: { kind: 'firstRush', rating: 600 } }
	],
	{ daysDone: 0 }
);
export const WITH_RUSH = plan([RUSH_TASK, PUZZLES_TASK]);
export const withoutPuzzles = (plan: Plan): Plan => ({
	...plan,
	daily: null,
	tasks: plan.tasks.map((task) => ({
		...task,
		needsPuzzles: !['review', 'mistakes'].includes(task.kind.kind)
	}))
});

const { explanation, label } = REVIEW.positions[21]!.played!;
export const LATEST: LatestGame = {
	game: GAME,
	moment: {
		ply: 21,
		uci: 'e2e3',
		fen: 'r3k2r/pppqp1bp/2n1bpp1/3n4/2QP3P/2N1PN2/PP3PP1/2BRKB1R b Kkq - 0 11',
		played: 'e3',
		label,
		explanation
	}
};

export interface TodayMock {
	plan?: Plan;
	latest?: LatestGame | null;
	/** Why the plan can't be read. */
	notRead?: string;
	/** Why a task can't begin. */
	notStarted?: string;
	settings?: PlanSettingsDto;
}

export function mockToday({ plan: given = PLAN, latest = LATEST, notRead, notStarted, settings }: TodayMock) {
	let plan = given;
	let at: number | null = null;
	let wanted = settings ?? { minutes: 30, tasks: 3 };
	const change = (id: number | null, change: (task: Task) => Partial<Task>) => {
		plan = {
			...plan,
			tasks: plan.tasks.map((task) => (task.id === id ? { ...task, ...change(task) } : task))
		};
	};

	return {
		/** The pack is there. */
		install: () => {
			plan = { ...plan, tasks: plan.tasks.map((task) => ({ ...task, needsPuzzles: false })) };
		},
		/** A puzzle, or a run, is over. */
		count: (solved: number, ratingChange: number | null) =>
			change(at, (task) => ({
				done: task.done + 1,
				solved: task.solved + solved,
				seconds: task.seconds + 38,
				ratingChange: ratingChange === null ? null : (task.ratingChange ?? 0) + ratingChange,
				isFinished: task.done + 1 === task.amount
			})),
		/** `undefined` for a command that isn't of Today. */
		answer(command: string, args: Record<string, unknown>): unknown {
			switch (command) {
				case 'open_today':
					if (notRead !== undefined) throw { code: 'library', message: notRead };
					return plan;
				case 'latest_game':
					return latest;
				case 'start_task':
					if (notStarted !== undefined) throw { kind: 'invalidInput', message: notStarted };
					at = args['id'] as number;
					return plan;
				case 'open_daily_puzzle':
				case 'look_at_task':
					return null;
				case 'leave_task':
					at = null;
					return null;
				case 'finish_review_task':
					change(at, () => ({ done: 1, isFinished: true, seconds: 412 }));
					at = null;
					return plan;
				case 'replace_task':
					change(args['id'] as number, () => ({ ...THEME_TASK, id: 9 }));
					plan = { ...plan, canReplace: false };
					return plan;
				case 'plan_settings':
					return wanted;
				case 'set_plan_settings':
					wanted = args['settings'] as PlanSettingsDto;
					return null;
				case 'open_review':
					return { game: GAME, study: GAME_STUDY };
				case 'watch_review':
					(args['events'] as Channel<Report>).onmessage(REVIEW);
					return null;
				default:
					return undefined;
			}
		}
	};
}
