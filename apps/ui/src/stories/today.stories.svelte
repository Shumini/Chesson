<!-- The plan of the day (UF-04): Today, a task with its strip, and the result. `mock-training.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
	import type { Plan, Task } from '#lib/today/format.ts';
	import TaskDone from '#lib/today/TaskDone.svelte';
	import { imports } from '#lib/library/import.svelte.ts';
	import { mode } from '#lib/training/mode.svelte.ts';
	import { mistakes } from '#lib/training/mistakes.svelte.ts';
	import { rush } from '#lib/training/rush.svelte.ts';
	import { training } from '#lib/training/training.svelte.ts';
	import { today } from '#lib/today/today.svelte.ts';
	import {
		BEGUN,
		DAILY,
		DONE,
		FIRST,
		LATEST,
		PLAN,
		plan,
		PUZZLES_TASK,
		THEME_TASK,
		WITH_RUSH,
		withoutPuzzles
	} from './mock-today.ts';
	import { asked, installPack, mockTraining } from './mock-training.ts';
	import TodayDemo from './TodayDemo.svelte';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	interface Result {
		task: Task;
		plan: Plan;
	}

	const { Story } = defineMeta({
		title: 'Today/Screen',
		parameters: {
			layout: 'fullscreen',
			viewport: {
				options: {
					desktop: { name: 'Desktop', styles: { width: '1280px', height: '820px' } },
					small: { name: 'Smallest window', styles: { width: '960px', height: '640px' } },
					phone: { name: 'Phone', styles: { width: '393px', height: '852px' } }
				}
			}
		},
		beforeEach: () => {
			mode.now = 'rated';
			imports.open = false;
			for (const { board } of [training, mistakes, rush]) board.lay(null);
			training.state = null;
			mistakes.state = null;
			rush.state = null;
		}
	});

	const given =
		(...mock: Parameters<typeof mockTraining>) =>
		async () => {
			const cleanUp = mockTraining(...mock);
			// What was open in the story before.
			await today.leave();
			today.closeResult();
			today.plan = null;
			return cleanUp;
		};

	const card = (name: string | RegExp) => screen.findByRole('article', { name });
	const button = (name: string | RegExp) => screen.findByRole('button', { name });
	/** The buttons for the main thing to do. There is one at most (NFR-USE-05). */
	const mainButtons = () =>
		Array.from(document.querySelectorAll('[data-slot=button]'))
			.filter((button) => button.className.includes('bg-primary '))
			.map((button) => button.textContent.trim());
	const commands = () => asked.mock.calls.map(([command]) => command);

	/** Finishes a puzzle without solving it. */
	async function miss() {
		await userEvent.click(await button('Show solution'));
		await screen.findByText('The solution');
	}

	const download = (state: Job['state'], done: number | null): Job => ({
		id: 4,
		work: { kind: 'download', pack: 'starter', waitingUntil: null },
		state,
		progress: done === null ? null : { done, of: 22_000_000 },
		secondsLeft: null
	});
</script>

{#snippet demo()}
	<TodayDemo />
{/snippet}

{#snippet result({ task, plan }: Result)}
	<div class="h-screen bg-background">
		<TaskDone
			{task}
			{plan}
			next={plan.tasks.find(({ isFinished }) => !isFinished) ?? null}
			onnext={fn()}
			onback={fn()}
		/>
	</div>
{/snippet}

<!-- Verifies: FR-TOD-02, FR-TOD-07, UF-04, NFR-USE-05 -->
<Story
	name="A new day"
	globals={desktop}
	template={demo}
	beforeEach={given()}
	play={async () => {
		await expect(await screen.findByRole('heading', { level: 1, name: 'Today' })).toHaveFocus();
		await expect(screen.getByText('Monday 21 December')).toBeVisible();
		await expect(screen.getByText('0 of 3 done, 30 minutes')).toBeVisible();
		const review = within(await card('Review your game against Ben Okafor'));
		await expect(review.getByText('Your accuracy in it was 80%.')).toBeVisible();
		await expect(review.getByText('10 min')).toBeVisible();
		await expect(
			within(await card('Correct 10 of your mistakes')).getByText(
				'You have solved 3 of the 15 puzzles from your own games.'
			)
		).toBeVisible();
		await expect(
			within(await card('Solve 10 puzzles')).getByText('They match your puzzle rating of 1676.')
		).toBeVisible();
		await expect(mainButtons()).toEqual(['Start']);
		const game = screen.getByRole('region', { name: 'Latest game' });
		await expect(game).toHaveTextContent(/Against Ben Okafor\s*Lost\s*18 Dec 2026\s*Accuracy 80%/);
		await expect(within(game).getByText('Blunder')).toBeVisible();
		await expect(within(game).getByText('Allows a discovered attack')).toBeVisible();
		await expect(screen.getByText('You have finished your plan on 12 days.')).toBeVisible();
	}}
/>

<!-- Verifies: FR-TOD-05, UF-04 -->
<Story
	name="Left midway"
	globals={small}
	template={demo}
	beforeEach={given({ today: { plan: BEGUN } })}
	play={async () => {
		await expect(await screen.findByText('1 of 3 done, 30 minutes')).toBeVisible();
		const mistakes = within(await card('Correct 10 of your mistakes'));
		await expect(mistakes.getByText('6 of 10 done')).toBeVisible();
		await expect(mainButtons()).toEqual(['Continue']);
		const review = within(await card(/^Review/));
		await expect(review.getByText('Done')).toBeVisible();
		await expect(review.queryByRole('button')).toBeNull();
	}}
/>

<!-- A game of today stands above the tasks. Verifies: UF-04 -->
<Story
	name="Phone"
	globals={phone}
	template={demo}
	beforeEach={given({
		today: { latest: { ...LATEST, game: { ...LATEST.game, playedOn: '2026-12-21' } } }
	})}
	play={async () => {
		const game = await screen.findByRole('region', { name: 'Latest game' });
		const first = await card(/^Review/);
		await expect(game.getBoundingClientRect().bottom).toBeLessThan(first.getBoundingClientRect().top);
		await userEvent.click(within(game).getByRole('button', { name: 'Open the review' }));
		await expect(commands()).toContain('open_review');
	}}
/>

<!-- Verifies: FR-TOD-03, FR-TOD-06, FR-APP-06, UF-01 -->
<Story
	name="Without games"
	globals={desktop}
	template={demo}
	beforeEach={given({ today: { plan: FIRST, latest: null } })}
	play={async () => {
		await card('Solve 10 puzzles: Fork');
		await expect(screen.getByText('You have tried none of these so far.')).toBeVisible();
		await expect(
			screen.getByText('It would be your first one. The puzzles begin at a rating of 600.')
		).toBeVisible();
		await expect(screen.queryByText(/You have finished your plan/)).toBeNull();
		await expect(screen.queryByRole('region', { name: 'Latest game' })).toBeNull();
		await expect(screen.getByText('Add your games to get a plan built on your own mistakes.')).toBeVisible();
		await userEvent.click(await button('Add your games'));
		await expect(imports.open).toBe(true);
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="Games of nobody known"
	globals={desktop}
	template={demo}
	beforeEach={given({ today: { plan: { ...FIRST, isPlayerUnknown: true }, latest: null } })}
	play={async () => {
		await expect(await screen.findByText(/^Your games name no player that is you\./)).toBeVisible();
		await expect(screen.queryByRole('button', { name: 'Add your games' })).toBeNull();
		await expect(screen.getByRole('link', { name: 'Open your profile' })).toHaveAttribute(
			'href',
			'/settings/profile'
		);
	}}
/>

<!-- Verifies: FR-TOD-08 -->
<Story
	name="Puzzle of the day"
	globals={small}
	template={demo}
	beforeEach={given()}
	play={async () => {
		const daily = within(await screen.findByRole('region', { name: 'Puzzle of the day' }));
		await expect(daily.getByText('White moves.')).toBeVisible();
		await userEvent.click(daily.getByRole('button', { name: 'Solve it' }));
		await waitFor(() => expect(commands()).toContain('open_training'));
		await expect(commands().indexOf('open_daily_puzzle')).toBeLessThan(commands().indexOf('open_training'));
		await expect(mode.now).toBe('rated');
		// Train says what it is, and none of the themes that the player chose.
		await expect(await screen.findByText('Puzzle of the day')).toBeVisible();
	}}
/>

<Story
	name="Puzzle of the day missed"
	globals={desktop}
	template={demo}
	beforeEach={given({ today: { plan: { ...PLAN, daily: { ...DAILY, solved: false } } } })}
	play={async () => {
		const daily = within(await screen.findByRole('region', { name: 'Puzzle of the day' }));
		await expect(daily.getByText('Not solved')).toBeVisible();
		await expect(daily.queryByRole('button')).toBeNull();
	}}
/>

<Story
	name="Day done"
	globals={desktop}
	template={demo}
	beforeEach={given({
		today: { plan: { ...DONE, daily: { ...DAILY, solved: true } }, latest: { ...LATEST, moment: null } }
	})}
	play={async () => {
		await expect(await screen.findByText('Your plan for today is done.')).toBeVisible();
		await expect(screen.getByText('Nobody made a serious mistake.')).toBeVisible();
		await expect(mainButtons()).toEqual([]);
	}}
/>

<!-- Verifies: FR-TOD-04, UF-04 -->
<Story
	name="Another task"
	globals={desktop}
	template={demo}
	beforeEach={given()}
	play={async () => {
		await userEvent.click(await button('Swap: Solve 10 puzzles'));
		await expect(await screen.findByRole('heading', { name: 'Solve 10 puzzles: Fork' })).toHaveFocus();
		await expect(screen.getByText('You solved 40% of the 25 puzzles that you tried.')).toBeVisible();
		// Once a day.
		await expect(screen.queryByRole('button', { name: /^Swap/ })).toBeNull();
	}}
/>

<!-- Verifies: UF-04 -->
<Story
	name="Without puzzles"
	globals={desktop}
	template={demo}
	beforeEach={given({ empty: true, today: { plan: withoutPuzzles(FIRST), latest: null } })}
	play={async () => {
		const first = within(await card('Solve 10 puzzles'));
		await expect(await first.findByText('Needs a 22 MB download.')).toBeVisible();
		await expect(within(await card(/Fork/)).getByText('Needs a puzzle download.')).toBeVisible();
		await expect(mainButtons()).toEqual(['Download']);
		await userEvent.click(first.getByRole('button', { name: 'Download' }));
		await expect(asked).toHaveBeenCalledWith('download_pack', { pack: 'starter' });
		installPack();
		await expect(await button('Start: Solve 10 puzzles')).toBeVisible();
	}}
/>

<!-- What needs no puzzles comes first. -->
<Story
	name="Downloading the puzzles"
	globals={desktop}
	template={demo}
	beforeEach={given({
		empty: true,
		today: { plan: withoutPuzzles(PLAN) },
		jobs: [download({ kind: 'running' }, 9_000_000)]
	})}
	play={async () => {
		const waiting = within(await card('Solve 10 puzzles'));
		await expect(waiting.getByText('9 MB of 22 MB')).toBeVisible();
		await expect(waiting.getByRole('progressbar')).toBeVisible();
		await expect(mainButtons()).toEqual(['Start']);
	}}
/>

<Story
	name="Download failed"
	globals={desktop}
	template={demo}
	beforeEach={given({
		empty: true,
		today: { plan: withoutPuzzles(FIRST), latest: null },
		jobs: [download({ kind: 'failed', reason: 'GitHub can’t be reached.' }, 9_000_000)]
	})}
	play={async () => {
		await expect(await screen.findByRole('alert')).toHaveTextContent('GitHub can’t be reached.');
		await userEvent.click(await button('Retry'));
		await expect(asked).toHaveBeenCalledWith('change_job', { id: 4, change: 'resume' });
	}}
/>

<Story
	name="Without puzzles, offline"
	globals={desktop}
	template={demo}
	beforeEach={given({
		empty: true,
		offline: true,
		today: {
			plan: withoutPuzzles(FIRST),
			latest: { game: { ...LATEST.game, whiteAccuracy: null }, moment: null }
		}
	})}
	play={async () => {
		await expect(await screen.findByText('Turn off Stay offline to download puzzles.')).toBeVisible();
		await expect(screen.getByText('Not reviewed yet.')).toBeVisible();
	}}
/>

<Story
	name="Not readable"
	globals={desktop}
	template={demo}
	beforeEach={given({ today: { notRead: 'The library can’t be read.' } })}
	play={async () => {
		await expect(await screen.findByText('The library can’t be read.')).toBeVisible();
		await expect(await button('Try again')).toBeVisible();
	}}
/>

<Story
	name="A task that can't begin"
	globals={desktop}
	template={demo}
	beforeEach={given({ today: { notStarted: 'This task is not in the plan any more.' } })}
	play={async () => {
		await userEvent.click(await button(/^Start: Solve/));
		await expect(await screen.findByRole('alert')).toHaveTextContent(
			'This task is not in the plan any more.'
		);
	}}
/>

<!-- A task from its start to its result, and on to the next one. Verifies: UF-04, FR-TOD-05 -->
<Story
	name="Solving a task"
	globals={desktop}
	template={demo}
	beforeEach={given({
		today: {
			plan: plan([{ ...PUZZLES_TASK, amount: 2 }, THEME_TASK])
		}
	})}
	play={async ({ step }) => {
		await userEvent.click(await button('Start: Solve 2 puzzles'));
		const strip = within(await screen.findByRole('region', { name: 'Your task' }));
		await expect(strip.getByText('0 of 2 done')).toBeVisible();
		await step('nothing else to go to', async () => {
			await expect(await screen.findByRole('heading', { name: 'Rated puzzles' })).toHaveFocus();
			await expect(screen.queryByRole('navigation', { name: 'Main' })).toBeNull();
			await expect(screen.queryByRole('button', { name: 'Rated puzzles' })).toBeNull();
			await expect(screen.queryByRole('tab')).toBeNull();
		});
		await screen.findByRole('gridcell', { name: /^g3, black bishop/ });
		await miss();
		await expect(await strip.findByText('1 of 2 done')).toBeVisible();
		await userEvent.click(await button('Next puzzle'));
		await screen.findByText('White to move');
		await screen.findByRole('gridcell', { name: /^g3, black bishop/ });
		await miss();
		await userEvent.click(await button('Finish task'));
		await step('the result', async () => {
			await expect(await screen.findByRole('heading', { name: 'Task done' })).toHaveFocus();
			await expect(document.querySelector('[data-slot=task-result]')).toHaveTextContent(
				/Solved\s*0 of 2\s*Time\s*1 minute\s*Puzzle rating\s*−22/
			);
			await expect(screen.getByRole('navigation', { name: 'Main' })).toBeVisible();
		});
		await userEvent.click(await button('Next task'));
		await expect(await screen.findByText('Solve 10 puzzles: Fork')).toBeVisible();
		await userEvent.click(await button('Exit'));
		await expect(await screen.findByText('1 of 2 done, 30 minutes')).toBeVisible();
		await expect(commands().filter((command) => command === 'leave_task')).toHaveLength(2);
	}}
/>

<Story
	name="At a task"
	globals={small}
	template={demo}
	beforeEach={given({ today: { plan: plan([{ ...THEME_TASK, done: 6 }, PUZZLES_TASK]) } })}
	play={async () => {
		await userEvent.click(await button(/^Continue/));
		const strip = await screen.findByRole('region', { name: 'Your task' });
		await expect(within(strip).getByText('6 of 10 done')).toBeVisible();
		await screen.findByRole('gridcell', { name: /^g3, black bishop/ });
	}}
/>

<!-- The player says when they have seen enough. Verifies: UF-04 -->
<Story
	name="Reviewing as a task"
	globals={desktop}
	template={demo}
	beforeEach={given()}
	play={async () => {
		await userEvent.click(await button(/^Start: Review/));
		await screen.findByRole('region', { name: 'Your task' });
		const recap = await screen.findByRole('dialog');
		await userEvent.click(within(recap).getByRole('button', { name: /review/i }));
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await userEvent.click(await button('Finish task'));
		await expect(await screen.findByRole('heading', { name: 'Task done' })).toBeVisible();
		await expect(document.querySelector('[data-slot=task-result]')).toHaveTextContent(
			/Your accuracy\s*80%\s*Time\s*7 minutes/
		);
	}}
/>

<!-- Only the run that the task asks for. Verifies: UF-04 -->
<Story
	name="A rush as a task"
	globals={phone}
	template={demo}
	beforeEach={given({ today: { plan: WITH_RUSH }, rush: { milliseconds: 1500 } })}
	play={async () => {
		await userEvent.click(await button(/^Start: Play/));
		await userEvent.click(await button(/^5 minutes/));
		await expect(screen.queryByRole('button', { name: /Survival|^3 minutes/ })).toBeNull();
		await screen.findByRole('gridcell', { name: /^g3, black bishop/ });
		await userEvent.type(await screen.findByRole('combobox', { name: 'Type a move' }), 'Rxe7{Enter}');
		await userEvent.click(await button('Finish task'));
		await expect(await screen.findByRole('heading', { name: 'Task done' })).toBeVisible();
	}}
/>

<Story
	name="Result of the last task"
	args={{ task: DONE.tasks[2]!, plan: DONE } as Result}
	globals={phone}
	template={result}
	play={async () => {
		await expect(screen.getByText('+23')).toBeVisible();
		await expect(screen.getByText('Your plan for today is done.')).toBeVisible();
		await expect(screen.getByText('You have finished your plan on 12 days.')).toBeVisible();
		await expect(mainButtons()).toEqual(['Back to Today']);
	}}
/>

<Story
	name="Result of the mistakes"
	args={{ task: DONE.tasks[1]!, plan: { ...DONE, tasks: [DONE.tasks[1]!, PUZZLES_TASK] } } as Result}
	globals={desktop}
	template={result}
	play={async () => {
		await expect(screen.getByText('8 of 10')).toBeVisible();
		await expect(screen.queryByText('Puzzle rating')).toBeNull();
		await expect(mainButtons()).toEqual(['Next task']);
	}}
/>
