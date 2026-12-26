<!-- A puzzle rush on the Train screen (FR-TAC-07, UF-05). `mock-rush.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { tick } from 'svelte';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { mode } from '#lib/training/mode.svelte.ts';
	import { Rush, rush as shared } from '#lib/training/rush.svelte.ts';
	import RushScreen from '#lib/training/RushScreen.svelte';
	import { training as sharedTraining } from '#lib/training/training.svelte.ts';
	import TrainPage from '../routes/train/+page.svelte';
	import type { RushMock } from './mock-rush.ts';
	import { asked, mockTraining } from './mock-training.ts';
	import { mod } from '../../.storybook/keys.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Train/Rush',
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
	let rush = $state.raw(new Rush());

	const given =
		(mock: RushMock = {}) =>
		async () => {
			onanalyse.mockClear();
			const cleanUp = mockTraining({ rush: mock });
			rush = new Rush();
			await rush.open();
			return () => {
				rush.leave();
				cleanUp();
			};
		};

	const page = () => {
		sharedTraining.state = null;
		sharedTraining.board.lay(null);
		shared.state = null;
		mode.now = 'rated';
		return mockTraining();
	};

	const TWELVE = [
		true,
		true,
		true,
		false,
		true,
		true,
		true,
		true,
		true,
		false,
		true,
		true,
		true,
		true,
		false
	];

	/** The opponent of a new puzzle has moved. */
	const myTurn = (root: HTMLElement) =>
		waitFor(() => {
			const { getByRole } = within(root);
			void expect(getByRole('gridcell', { name: /^g3, black bishop/ })).toBeVisible();
			void expect(getByRole('gridcell', { name: /^e7, black rook/ })).toBeVisible();
		});

	async function type(root: HTMLElement, move: string) {
		await userEvent.type(
			await within(root).findByRole('combobox', { name: 'Type a move' }),
			`${move}{Enter}`
		);
	}

	const played = () => asked.mock.calls.filter(([command]) => command === 'play_in_rush').length;

	/** What the live regions say, one after the other. */
	const says = (root: HTMLElement, text: string) =>
		waitFor(() =>
			expect(
				within(root)
					.getAllByRole('status')
					.map((region) => region.textContent)
			).toContain(text)
		);
	const mark = (root: HTMLElement) =>
		root.querySelector('[data-slot=board-mark] [data-slot=seal]')?.getAttribute('data-kind') ?? null;
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<RushScreen {rush} {onanalyse} />
	</div>
{/snippet}

{#snippet whole()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<TrainPage />
	</div>
{/snippet}

<!-- Verifies: FR-TAC-07 -->
<Story
	name="Choose a run"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('button', { name: '3 minutes Best: 12' })).toBeVisible();
		await expect(canvas.getByRole('button', { name: '5 minutes Not played yet' })).toBeVisible();
		await expect(canvas.getByRole('button', { name: 'Survival No time limit Best: 21' })).toBeVisible();
	}}
/>

<!-- The time starts with the first move, a mistake brings the next puzzle, and the third ends the run.
     Verifies: FR-TAC-07, NFR-A11Y-02, NFR-A11Y-03 -->
<Story
	name="A whole run"
	globals={desktop}
	template={app}
	beforeEach={given({ bests: [0, null, null] })}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: /^3 minutes/ }));
		await myTurn(canvasElement);
		await says(canvasElement, 'bishop takes g3. White to move. The time starts with your first move.');
		await expect(canvas.getByText('3:00')).toBeVisible();

		await step('a puzzle solved', async () => {
			await type(canvasElement, 'Rxe7');
			await canvas.findByRole('gridcell', { name: /^b1, black queen/ });
			await type(canvasElement, 'Nc1');
			await canvas.findByRole('gridcell', { name: /^c1, black queen/ });
			await type(canvasElement, 'Qxc1');
			await expect(canvas.getByText('Solved').nextElementSibling).toHaveTextContent('1');
			await myTurn(canvasElement);
			await waitFor(() => expect(canvas.queryByText('3:00')).toBeNull());
		});
		await step('three mistakes', async () => {
			for (const count of [1, 2]) {
				await type(canvasElement, 'hxg3');
				await canvas.findByText(`${count} of 3`);
				await waitFor(() => expect(mark(canvasElement)).toBeNull());
				await myTurn(canvasElement);
				await waitFor(() => expect(canvas.getByRole('combobox')).toHaveValue(''));
				// Who types moves goes on typing.
				await expect(canvas.getByRole('combobox')).toHaveFocus();
			}
			await userEvent.type(canvas.getByRole('combobox'), 'hxg3{Enter}');
			await waitFor(() => expect(mark(canvasElement)).toBe('miss'));
			await says(
				canvasElement,
				'h takes g3 is not the best move. That was the third mistake, so the run is over.'
			);
		});
		await expect(await canvas.findByText('Three mistakes. This is your new best.')).toBeVisible();
		await expect(canvas.getByText('1 puzzle solved')).toBeVisible();
		await expect(canvas.getByRole('heading', { name: 'Puzzle rush' })).toHaveFocus();
		await says(canvasElement, 'You solved 1 puzzle. Three mistakes. This is your new best.');
		await expect(played()).toBe(6);
		await expect(canvas.getByRole('button', { name: 'Play again' })).toBeVisible();
	}}
/>

<Story
	name="Running"
	globals={desktop}
	template={app}
	beforeEach={given({
		run: { kind: 'fiveMinutes', went: [true, true, true, false, true, true] },
		milliseconds: 187_000
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await expect(canvas.getByText('1 of 3')).toBeInTheDocument();
		await expect(canvas.getByText(/^3:0\d$/)).toBeVisible();
	}}
/>

<!-- Verifies: FR-TAC-07, NFR-A11Y-03 -->
<Story
	name="Time up"
	globals={desktop}
	template={app}
	beforeEach={given({
		run: { kind: 'threeMinutes', went: [true, true] },
		milliseconds: 1500
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(
			await canvas.findByText('The time is up. Your best is 12.', {}, { timeout: 4000 })
		).toBeVisible();
		await expect(canvas.getByText('2 puzzles solved')).toBeVisible();
		await expect(canvas.queryByRole('combobox')).toBeNull();
	}}
/>

<!-- Survival has no clock. Ending it leaves the score. Verifies: FR-TAC-07 -->
<Story
	name="Survival"
	globals={desktop}
	template={app}
	beforeEach={given({ run: { kind: 'survival', went: [true, false, true] } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await expect(canvas.queryByText('Time left')).toBeNull();
		// Played twice, as by a double click, it is one mistake.
		await Promise.all([rush.play('h2g3'), rush.play('h2g3')]);
		await expect(canvas.getByText('2 of 3')).toBeInTheDocument();
		await userEvent.click(canvas.getByRole('button', { name: 'End the run' }));
		await expect(await canvas.findByText(/^You ended the run\./)).toBeVisible();
		await expect(canvas.getByRole('heading', { name: 'Puzzle rush' })).toHaveFocus();
	}}
/>

<!-- Every puzzle of the run can be looked at again. Verifies: FR-TAC-10, FR-ACC-02 -->
<Story
	name="Over"
	globals={desktop}
	template={app}
	beforeEach={given({ run: { kind: 'threeMinutes', went: TWELVE, end: 'missed' }, bests: [14, 9, 21] })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const missed = canvas.getByRole('button', { name: 'Puzzle 4, rated 720: missed' });
		await userEvent.click(missed);
		await expect(missed).toHaveAttribute('aria-pressed', 'true');
		await expect(canvas.getByText(/^The puzzle's rating is 720\. Themes: /)).toBeVisible();
		// It begins where the player did.
		await myTurn(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Next move' }));
		await expect(await canvas.findByRole('gridcell', { name: /^e7, white rook/ })).toBeVisible();
		await userEvent.click(canvas.getByRole('button', { name: 'Analyze' }));
		await expect(onanalyse).toHaveBeenCalledWith(1003);
		await userEvent.click(canvas.getByRole('button', { name: 'Game on Lichess' }));
		await expect(asked).toHaveBeenCalledWith('open_puzzle_game', { puzzle: { kind: 'rush', number: 1003 } });
	}}
/>

<Story
	name="Small window"
	globals={small}
	template={app}
	beforeEach={given({ run: { kind: 'threeMinutes', went: [true, false] } })}
/>

<Story
	name="Small window, over"
	globals={small}
	template={app}
	beforeEach={given({ run: { kind: 'threeMinutes', went: TWELVE, end: 'missed' } })}
/>

<!-- Verifies: NFR-USE-06 -->
<Story
	name="Phone"
	globals={phone}
	template={app}
	beforeEach={given({ run: { kind: 'threeMinutes', went: [true, false] } })}
	play={async ({ canvasElement }) => {
		await myTurn(canvasElement);
		const field = within(canvasElement).getByRole('combobox', { name: 'Type a move' });
		const { top } = field.getBoundingClientRect();
		// Nothing jumps when the opponent of a new puzzle moves.
		rush.board.at = 0;
		await tick();
		await expect(field.getBoundingClientRect().top).toBe(top);
		rush.board.at = 1;
	}}
/>

<Story
	name="Phone, over"
	globals={phone}
	template={app}
	beforeEach={given({ run: { kind: 'threeMinutes', went: TWELVE, end: 'timeUp' } })}
/>

<!-- The heading of the screen opens the menu of modes, and the command palette has them too. Verifies: UF-05, FR-APP-04 -->
<Story
	name="Changing the mode"
	globals={desktop}
	template={whole}
	beforeEach={page}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Rated puzzles' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'Puzzle rush' }));
		await expect(await canvas.findByText('How many can you solve?')).toBeVisible();
		await waitFor(() => expect(asked).toHaveBeenCalledWith('leave_training', expect.anything()));
		await waitFor(() => expect(canvas.getByRole('heading', { name: 'Puzzle rush' })).toHaveFocus());
		await userEvent.keyboard(mod('k'));
		await userEvent.type(await screen.findByRole('combobox'), 'rated puzzles{Enter}');
		await expect(await canvas.findByText('White to move')).toBeVisible();
	}}
/>
