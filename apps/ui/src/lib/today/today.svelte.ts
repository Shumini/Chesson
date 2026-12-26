/** The plan of the day, the task that the player is at, and their latest game (FR-TOD-01 to 08, UF-04). Rust has it all. */

import { commands } from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';
import type { LatestGame, Plan, Task } from './format.ts';

export class Today {
	/** `null` until Rust has answered. */
	plan = $state.raw<Plan | null>(null);
	/** `null` if there is none. */
	latest = $state.raw<LatestGame | null>(null);
	/** Why something didn't work. */
	error = $state<string | null>(null);

	#at = $state<Task['id'] | null>(null);
	#ended = $state<Task['id'] | null>(null);
	/** One command after the other, so that an old answer never replaces a newer one. */
	#asking: Promise<void> = Promise.resolve();
	/** A read that hasn't begun yet. It will see everything that changes until then. */
	#waiting: Promise<void> | null = null;

	/** The task that the player is at. What they do counts for it. */
	readonly task: Task | null = $derived(this.#find(this.#at));
	/** The one that they have just finished, while its result is on the screen. */
	readonly result: Task | null = $derived(this.#find(this.#ended));
	/** The first one that the player can begin with now. */
	readonly next: Task | null = $derived(
		this.plan?.tasks.find((task) => !task.isFinished && !task.needsPuzzles) ?? null
	);

	#find(id: Task['id'] | null): Task | null {
		return this.plan?.tasks.find((task) => task.id === id) ?? null;
	}

	/** Reads the plan and the latest game again. */
	read = (): Promise<void> =>
		(this.#waiting ??= this.#ask(async () => {
			this.#waiting = null;
			[this.plan, this.latest] = [await commands.openToday(), await commands.latestGame()];
		}));

	/** Begins with a task, or goes on with it. Whether that worked. */
	start = async (id: Task['id']): Promise<boolean> => {
		await this.#ask(async () => {
			this.plan = await commands.startTask(id);
			this.#at = id;
		});
		if (this.#at === id) return true;
		// The plan may be a new one.
		const { error } = this;
		await this.read();
		this.error ??= error;
		return false;
	};

	/** Puts the puzzle of the day on the board in Train. Whether that worked. */
	openDaily = async (): Promise<boolean> => {
		let isOpen = false;
		await this.#ask(async () => {
			await commands.openDailyPuzzle();
			isOpen = true;
		});
		return isOpen;
	};

	/** The player looks at their task, or at another screen. The time away doesn't count. */
	look = (isLooking: boolean): Promise<void> => this.#ask(() => commands.lookAtTask(isLooking));

	/** The player goes away from their task. It is kept how far they got. */
	leave = async (): Promise<void> => {
		if (this.#at === null) return;
		this.#at = null;
		await this.#ask(() => commands.leaveTask());
	};

	/** The task is done, and its result comes next. */
	finish = (): Promise<void> => {
		const { task } = this;
		if (!task) return Promise.resolve();
		return this.#ask(async () => {
			if (task.kind.kind === 'review') this.plan = await commands.finishReviewTask();
			else {
				await commands.leaveTask();
				this.plan = await commands.openToday();
			}
			this.#at = null;
			this.#ended = task.id;
		});
	};

	closeResult = (): void => {
		this.#ended = null;
	};

	/** Takes another task for this one, once a day. */
	replace = (id: Task['id']): Promise<void> =>
		this.#ask(async () => {
			this.plan = await commands.replaceTask(id);
		});

	#ask(work: () => Promise<unknown>): Promise<void> {
		this.#asking = this.#asking.then(async () => {
			try {
				await work();
				this.error = null;
			} catch (e) {
				this.error = messageOf(e);
			}
		});
		return this.#asking;
	}
}

export const today = new Today();
