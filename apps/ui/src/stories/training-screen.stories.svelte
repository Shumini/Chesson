<!-- Rated puzzles on the Train screen (UF-05): a real puzzle. `mock-training.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
	import { mode } from '#lib/training/mode.svelte.ts';
	import PuzzleScreen from '#lib/training/PuzzleScreen.svelte';
	import { Training, training as shared } from '#lib/training/training.svelte.ts';
	import TrainPage from '../routes/train/+page.svelte';
	import { asked, installPack, mockTraining, PROGRESS } from './mock-training.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Train/Screen',
		parameters: {
			layout: 'fullscreen',
			// The room beside the sidebar or the rail, and above the bar of a phone.
			viewport: {
				options: {
					desktop: { name: 'Desktop', styles: { width: '1184px', height: '772px' } },
					small: { name: 'Smallest window', styles: { width: '896px', height: '640px' } },
					phone: { name: 'Phone', styles: { width: '393px', height: '716px' } }
				}
			}
		}
	});

	const onanalyse = fn();
	let training = $state.raw(new Training());

	/** The puzzle, once the opponent has moved. */
	const given =
		(mock: Parameters<typeof mockTraining>[0] = {}) =>
		async () => {
			onanalyse.mockClear();
			const cleanUp = mockTraining(mock);
			training = new Training();
			await training.open();
			return cleanUp;
		};
	/** The whole page, as the app opens it. */
	const page =
		(mock: Parameters<typeof mockTraining>[0] = {}) =>
		() => {
			shared.state = null;
			shared.board.lay(null);
			mode.now = 'rated';
			shared.progress = null;
			return mockTraining(mock);
		};

	const actions = () =>
		asked.mock.calls
			.filter(([command]) => command === 'act_on_puzzle')
			.map(([, args]) => (args as { action: { kind: string } }).action.kind);

	const myTurn = (root: HTMLElement) =>
		waitFor(() => expect(within(root).getByRole('gridcell', { name: /^g3, black bishop/ })).toBeVisible());

	async function type(root: HTMLElement, move: string) {
		await userEvent.type(
			await within(root).findByRole('combobox', { name: 'Type a move' }),
			`${move}{Enter}`
		);
	}

	/** The seal with a tick or a cross on the board. */
	const mark = (root: HTMLElement) =>
		root.querySelector('[data-slot=board-mark] [data-slot=seal]')?.getAttribute('data-kind') ?? null;

	const tab = async (root: HTMLElement, name: string) =>
		userEvent.click(within(root).getByRole('tab', { name }));

	const download: Job = {
		id: 1,
		work: { kind: 'download', pack: 'starter', waitingUntil: null },
		state: { kind: 'running' },
		progress: { done: 11_000_000, of: 22_000_000 },
		secondsLeft: 20
	};
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<PuzzleScreen {training} {onanalyse} />
	</div>
{/snippet}

{#snippet offline()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<PuzzleScreen {training} {onanalyse} offline />
	</div>
{/snippet}

{#snippet whole()}
	<div class="h-screen bg-background"><TrainPage /></div>
{/snippet}

<!-- The opponent's move is played first, then it is the player's turn. Verifies: FR-TAC-04, FR-TAC-01 -->
<Story
	name="To move"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('gridcell', { name: /^f2, black bishop/ })).toBeVisible();
		await myTurn(canvasElement);
		await expect(canvas.getByText('White to move')).toBeVisible();
		await expect(canvas.getByText('1676')).toBeVisible();
		await waitFor(() =>
			expect(canvas.getAllByRole('status').map((region) => region.textContent)).toContain(
				'bishop takes g3. White to move. Find the best move.'
			)
		);
		await expect(canvas.queryByText(/Themes: /)).toBeNull();
	}}
/>

<!-- Verifies: FR-TAC-04, FR-TAC-02, FR-ACC-01 -->
<Story
	name="Solved"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await type(canvasElement, 'Rxe7');
		await expect(await canvas.findByText('Right')).toBeVisible();
		await canvas.findByRole('gridcell', { name: /^b1, black queen/ });
		await type(canvasElement, 'Nc1');
		await canvas.findByRole('gridcell', { name: /^c1, black queen/ });
		await type(canvasElement, 'Qxc1');
		await expect(await canvas.findByText('Solved')).toBeVisible();
		await expect(canvas.getByText('+14')).toBeVisible();
		await expect(canvas.getByText('1690')).toBeVisible();
		await expect(canvas.getByText(/^The puzzle's rating is 1913\. Themes: /)).toBeVisible();
		await waitFor(() => expect(mark(canvasElement)).toBe('good'));
		await expect(canvas.getByRole('heading', { name: 'Rated puzzles' })).toHaveFocus();
		await expect(canvas.queryByRole('combobox')).toBeNull();
	}}
/>

<!-- A wrong move is shown as wrong, and the player can try again. Verifies: FR-TAC-04, NFR-A11Y-04 -->
<Story
	name="Wrong move"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await step('taken back and played right', async () => {
			await type(canvasElement, 'hxg3');
			await userEvent.click(await canvas.findByRole('button', { name: 'Try again' }));
			await expect(await canvas.findByRole('button', { name: 'Hint' })).toBeVisible();
			await expect(canvas.getByRole('gridcell', { name: /^g3, black bishop/ })).toBeVisible();
			// Who types moves goes on typing.
			await expect(canvas.getByRole('combobox', { name: 'Type a move' })).toHaveFocus();
		});
		await step('another move takes the wrong one back by itself', async () => {
			await type(canvasElement, 'hxg3');
			await canvas.findByRole('button', { name: 'Try again' });
			await type(canvasElement, 'hxg3');
			await waitFor(() => expect(actions()).toEqual(['play', 'retry', 'play', 'retry', 'play']));
		});
		await expect(canvas.getByText(/is not the best move$/)).toHaveTextContent('hxg3 is not the best move');
		await expect(mark(canvasElement)).toBe('miss');
		// It counts once.
		await expect(canvas.getByText('−11')).toBeVisible();
		await expect(canvas.getByText('1665')).toBeVisible();
	}}
/>

<!-- Verifies: FR-TAC-04 -->
<Story
	name="Hint"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Hint' }));
		await expect(await canvas.findByText('Move the marked piece')).toBeVisible();
		await expect(canvas.getByText('With a hint, the puzzle counts as failed.')).toBeVisible();
		await expect(canvas.getByText('−11')).toBeVisible();
		await waitFor(() => expect(canvasElement.querySelector('[data-slot=board-circle]')).not.toBeNull());
	}}
/>

<!-- The solution can be stepped through, and goes on to Analyze or to the game. Verifies: FR-TAC-04, FR-TAC-10, FR-ACC-02 -->
<Story
	name="Solution"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		// The shortcuts of the puzzle.
		await userEvent.keyboard('s');
		await expect(await canvas.findByText('The solution')).toBeVisible();
		await waitFor(() => expect(canvas.getByRole('gridcell', { name: /^c1, white queen/ })).toBeVisible(), {
			timeout: 5000
		});
		await userEvent.keyboard('{ArrowLeft}');
		await expect(await canvas.findByRole('gridcell', { name: /^c1, black queen/ })).toBeVisible();
		await userEvent.keyboard('{ArrowRight}');
		await userEvent.click(canvas.getByRole('button', { name: 'Analyze' }));
		await expect(onanalyse).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Game on Lichess' }));
		await expect(asked).toHaveBeenCalledWith('open_puzzle_game', expect.anything());
		// Pressed twice, it doesn't ask for a hint of the next puzzle.
		await userEvent.dblClick(canvas.getByRole('button', { name: 'Next puzzle' }));
		await expect(await canvas.findByText('White to move')).toBeVisible();
		await myTurn(canvasElement);
		await expect(actions().at(-1)).toBe('next');
		await userEvent.keyboard('s');
		await expect(await canvas.findByText('The solution')).toBeVisible();
	}}
/>

<!-- Verifies: NFR-REL-05 -->
<Story
	name="Offline"
	globals={desktop}
	template={offline}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await userEvent.keyboard('s');
		await expect(await canvas.findByRole('button', { name: 'Game on Lichess' })).toBeDisabled();
		await expect(canvas.getByRole('button', { name: 'Next puzzle' })).toBeEnabled();
	}}
/>

<!-- Verifies: FR-TAC-03 -->
<Story
	name="Themes"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await tab(canvasElement, 'Themes');
		const fork = await canvas.findByRole('checkbox', { name: 'Fork' });
		await expect(fork).toHaveAccessibleDescription('7 of 8 puzzles solved');
		await expect(canvas.getByRole('checkbox', { name: 'Smothered mate' })).toBeDisabled();
		// The second one doesn't wait for the first.
		await userEvent.click(fork);
		await expect(fork).toBeChecked();
		await userEvent.click(canvas.getByRole('checkbox', { name: 'Pin' }));
		await waitFor(() =>
			expect(asked).toHaveBeenCalledWith('choose_puzzle_themes', { themes: ['fork', 'pin'] })
		);
		await tab(canvasElement, 'Puzzle');
		await expect(await canvas.findByText('Fork and pin', { exact: false })).toBeVisible();
		await tab(canvasElement, 'Themes');
		await userEvent.click(await canvas.findByRole('button', { name: 'All themes' }));
		await waitFor(() => expect(canvas.getByRole('checkbox', { name: 'Fork' })).not.toBeChecked());
		await userEvent.click(canvas.getByRole('checkbox', { name: 'Fork' }));
	}}
/>

<!-- Verifies: FR-TAC-02 -->
<Story
	name="Progress"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await tab(canvasElement, 'Progress');
		const chart = await canvas.findByRole('slider', { name: 'Your puzzle rating' });
		await expect(chart).toHaveAttribute('aria-valuetext', '1676 on 10 Jan 2027');
		await expect(canvas.getByText('You solved 19 of 30 puzzles, 63%.')).toBeVisible();
		chart.focus();
		await userEvent.keyboard('{Home}');
		await expect(chart).toHaveAttribute('aria-valuetext', '1500 on 1 Jan 2027');
		await userEvent.keyboard('{ArrowRight}');
		await expect(canvas.getByText('1562 on 1 Jan 2027')).toBeVisible();
	}}
/>

<Story
	name="First puzzle"
	globals={desktop}
	template={app}
	beforeEach={given({
		isProvisional: true,
		progress: {
			attempts: 0,
			solved: 0,
			ratings: [],
			themes: PROGRESS.themes.map((theme) => ({ ...theme, attempts: 0, solved: 0 }))
		}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByText('1676?')).toBeVisible();
		await tab(canvasElement, 'Progress');
		await expect(await canvas.findByText(/^Your rating is drawn here/)).toBeVisible();
	}}
/>

<Story name="Small window" globals={small} template={app} beforeEach={given()} />

<Story
	name="Small window, themes"
	globals={small}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		await tab(canvasElement, 'Themes');
		await within(canvasElement).findByRole('checkbox', { name: 'Fork' });
	}}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Phone"
	globals={phone}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		await myTurn(canvasElement);
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Show solution' }));
		await within(canvasElement).findByRole('button', { name: 'Next puzzle' });
	}}
/>

<!-- Once the pack is there, the puzzles open. Verifies: FR-DAT-02, FR-APP-06, UF-05 -->
<Story
	name="No puzzles yet"
	globals={desktop}
	template={whole}
	beforeEach={page({ empty: true })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Download 22 MB' }));
		await expect(asked).toHaveBeenCalledWith('download_pack', { pack: 'starter' });
		installPack();
		await expect(await canvas.findByRole('heading', { name: 'Rated puzzles' })).toBeVisible();
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="No puzzles, offered"
	globals={desktop}
	template={whole}
	beforeEach={page({ empty: true })}
	play={async ({ canvasElement }) => {
		await expect(await within(canvasElement).findByText('300,000 puzzles')).toBeVisible();
	}}
/>

<Story
	name="No puzzles, on the way"
	globals={desktop}
	template={whole}
	beforeEach={page({ empty: true, jobs: [download] })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText('11 MB of 22 MB, less than a minute left')).toBeVisible();
		await userEvent.click(canvas.getByRole('button', { name: 'Cancel' }));
		await expect(asked).toHaveBeenCalledWith('change_job', { id: 1, change: 'cancel' });
	}}
/>

<Story
	name="No puzzles, download failed"
	globals={desktop}
	template={whole}
	beforeEach={page({
		empty: true,
		jobs: [
			{
				...download,
				state: { kind: 'failed', reason: 'There is not enough room on the disk. Free 340 MB and try again.' },
				progress: null,
				secondsLeft: null
			}
		]
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByRole('alert')).toHaveTextContent('There is not enough room');
		await userEvent.click(canvas.getByRole('button', { name: 'Retry' }));
		await expect(asked).toHaveBeenCalledWith('change_job', { id: 1, change: 'resume' });
	}}
/>

<Story
	name="No puzzles, GitHub not reached"
	globals={desktop}
	template={whole}
	beforeEach={page({ empty: true, offers: 'GitHub can’t be reached. Is this computer online?' })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByRole('alert')).toHaveTextContent('GitHub can’t be reached');
		await expect(canvas.getByRole('button', { name: 'Retry' })).toBeVisible();
	}}
/>

<Story
	name="No puzzles, offline"
	globals={desktop}
	template={whole}
	beforeEach={page({ empty: true, offline: true })}
	play={async ({ canvasElement }) => {
		await expect(
			await within(canvasElement).findByText('Turn off Stay offline to download puzzles.')
		).toBeVisible();
		await expect(asked).not.toHaveBeenCalledWith('offered_packs', expect.anything());
	}}
/>

<Story
	name="Not opened"
	globals={desktop}
	template={whole}
	beforeEach={page({ notOpened: 'The library can’t be read.' })}
	play={async () => {
		await expect(await screen.findByText('The library can’t be read.')).toBeVisible();
		// The other modes may work.
		await expect(screen.getByRole('button', { name: 'Rated puzzles' })).toBeVisible();
	}}
/>
