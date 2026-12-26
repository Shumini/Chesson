<!-- The player's own mistakes on the Train screen (UF-06). `mock-mistakes.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { gameList } from '#lib/library/games.svelte.ts';
	import { mistakes as shared, Mistakes } from '#lib/training/mistakes.svelte.ts';
	import MistakeScreen from '#lib/training/MistakeScreen.svelte';
	import { mode } from '#lib/training/mode.svelte.ts';
	import { training } from '#lib/training/training.svelte.ts';
	import TrainPage from '../routes/train/+page.svelte';
	import { reviewGame, type MistakesMock } from './mock-mistakes.ts';
	import { asked, mockTraining } from './mock-training.ts';
	import { mod } from '../../.storybook/keys.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Train/Your mistakes',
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
	const onreview = fn();
	let mistakes = $state.raw(new Mistakes());

	/** The first mistake, once the opponent has moved. */
	const given = (mock?: MistakesMock) => async () => {
		onanalyse.mockClear();
		onreview.mockClear();
		const cleanUp = mockTraining({ mistakes: mock });
		mistakes = new Mistakes();
		await mistakes.open();
		return cleanUp;
	};
	/** The whole page without a puzzle pack, as the app opens it. */
	const page = (now: typeof mode.now, mock?: MistakesMock) => (): (() => void) => {
		for (const { board } of [shared, training]) board.lay(null);
		shared.state = null;
		training.state = null;
		mode.now = now;
		const cleanUp = mockTraining({ empty: true, mistakes: mock });
		return () => {
			cleanUp();
			mode.now = 'rated';
		};
	};

	const myTurn = (root: HTMLElement) =>
		waitFor(() => expect(within(root).getByRole('gridcell', { name: /^d4, black knight/ })).toBeVisible());

	async function type(root: HTMLElement, move: string) {
		await userEvent.type(
			await within(root).findByRole('combobox', { name: 'Type a move' }),
			`${move}{Enter}`
		);
	}

	const spoken = (root: HTMLElement) =>
		within(root)
			.getAllByRole('status')
			.map((region) => region.textContent);

	/** What was played in the game, on the screen rather than spoken. */
	const lesson = (root: HTMLElement) => root.querySelector('[data-slot=lesson]');

	const LESSON = 'In the game you played Bg5, a blunder. Misses Nxd4, which wins back the lost material.';
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<MistakeScreen {mistakes} {onanalyse} {onreview} />
	</div>
{/snippet}

{#snippet whole()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<TrainPage />
	</div>
{/snippet}

<!-- The game with its opponent and date is there, but not what was played in it. Verifies: FR-TAC-05, UF-06 -->
<Story
	name="To move"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await expect(canvas.getByRole('heading', { name: 'Your mistakes' })).toHaveFocus();
		await expect(canvas.getByText('Your game against Ben Okafor, 18 Dec 2026')).toBeVisible();
		await expect(canvas.getByText('5 of 14 solved')).toBeVisible();
		await waitFor(() =>
			expect(spoken(canvasElement)).toContain(
				'knight takes d4. White to move. Find the move that you missed in this game.'
			)
		);
		await expect(lesson(canvasElement)).toBeNull();
		await expect(canvas.queryByText('Your rating')).toBeNull();
	}}
/>

<!-- Then the player sees what they played instead. Verifies: FR-TAC-05, FR-TAC-10, FR-ACC-01, UF-06 -->
<Story
	name="Solved"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await type(canvasElement, 'Nxd4');
		await expect(await canvas.findByText('Solved')).toBeVisible();
		await expect(canvas.getByText('6 of 14 solved')).toBeVisible();
		await expect(lesson(canvasElement)).toHaveTextContent(LESSON);
		await waitFor(() =>
			expect(spoken(canvasElement).join(' ')).toContain(
				'In the game you played bishop to g5, a blunder. Misses knight takes d4, which wins back the lost material.'
			)
		);
		await userEvent.click(canvas.getByRole('button', { name: 'Analyze' }));
		await expect(onanalyse).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Show in the review' }));
		await expect(onreview).toHaveBeenCalledWith(expect.objectContaining({ id: 12 }), 15);
	}}
/>

<!-- The same mistake again gives nothing away. Verifies: FR-TAC-04, FR-TAC-05, FR-ACC-02 -->
<Story
	name="Wrong move"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await type(canvasElement, 'Bg5');
		await expect(await canvas.findByText(/is not the best move$/)).toHaveTextContent(
			'Bg5 is not the best move'
		);
		await expect(lesson(canvasElement)).toBeNull();
	}}
/>

<!-- It still counts as failed, and the next one is seen from the other side. Verifies: FR-TAC-04, FR-TAC-05 -->
<Story
	name="Found at the second try"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await type(canvasElement, 'Bg5');
		await userEvent.click(await canvas.findByRole('button', { name: 'Try again' }));
		await type(canvasElement, 'Nxd4');
		await expect(await canvas.findByText('You found it')).toBeVisible();
		await expect(canvas.getByText('5 of 14 solved')).toBeVisible();
		await expect(lesson(canvasElement)).toBeVisible();
		await step('the next one, from another game', async () => {
			await userEvent.click(canvas.getByRole('button', { name: 'Next puzzle' }));
			await expect(await canvas.findByText('Your game against Cleo Brandt')).toBeVisible();
			await expect(await canvas.findByText('Black to move')).toBeVisible();
			await expect(lesson(canvasElement)).toBeNull();
		});
	}}
/>

<!-- Verifies: FR-TAC-04, UF-06 -->
<Story
	name="Solution"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await myTurn(canvasElement);
		await userEvent.keyboard('s');
		await expect(await canvas.findByText('The solution')).toBeVisible();
		await waitFor(() => expect(canvas.getByRole('gridcell', { name: /^d4, white knight/ })).toBeVisible());
		await expect(lesson(canvasElement)).toBeVisible();
	}}
/>

<Story
	name="All solved"
	globals={desktop}
	template={app}
	beforeEach={given({ puzzles: 14, solved: 13 })}
	play={async ({ canvasElement }) => {
		await myTurn(canvasElement);
		await type(canvasElement, 'Nxd4');
		await expect(
			await within(canvasElement).findByText(/^You have solved all of them\. They come again/)
		).toBeVisible();
	}}
/>

<Story
	name="Small window"
	globals={small}
	template={app}
	beforeEach={given({ puzzles: 14, solved: 13 })}
	play={async ({ canvasElement }) => {
		await myTurn(canvasElement);
		await type(canvasElement, 'Nxd4');
		await waitFor(() => expect(lesson(canvasElement)).toBeVisible());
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

<!-- They need no puzzle pack, so there is a way to them without one. Verifies: FR-TAC-05, FR-APP-04, FR-APP-06 -->
<Story
	name="Without a puzzle pack"
	globals={desktop}
	template={whole}
	beforeEach={page('rated')}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		const body = within(document.body);
		await canvas.findByRole('button', { name: 'Download 22 MB' });
		await step('from the menu', async () => {
			await userEvent.click(canvas.getByRole('button', { name: 'Rated puzzles' }));
			await userEvent.click(await body.findByRole('menuitemradio', { name: 'Your mistakes' }));
			await expect(await canvas.findByText('5 of 14 solved')).toBeVisible();
		});
		await step('and back from the command palette', async () => {
			await userEvent.keyboard(mod('k'));
			const palette = await body.findByRole('dialog', { name: 'Commands' });
			await userEvent.type(within(palette).getByRole('combobox'), 'rated puzzles');
			await userEvent.keyboard('{Enter}');
			await expect(await canvas.findByRole('button', { name: 'Download 22 MB' })).toBeVisible();
		});
	}}
/>

<!-- Verifies: FR-APP-06, UF-06 -->
<Story
	name="No reviewed games"
	globals={desktop}
	template={whole}
	beforeEach={page('mistakes', { mine: 0, puzzles: 0, solved: 0 })}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText(/Choose a game to review it\.$/)).toBeVisible();
		await expect(canvas.getByRole('link', { name: 'Choose a game' })).toHaveAttribute('href', '/history');
		// Nothing is asked about puzzle packs, which don't matter here.
		await expect(asked).not.toHaveBeenCalledWith('offered_packs', expect.anything());
		await step('a review that ends brings the first one', async () => {
			reviewGame();
			gameList.reload();
			await expect(await canvas.findByText('0 of 1 solved')).toBeVisible();
		});
	}}
/>

<Story
	name="Player not known"
	globals={desktop}
	template={whole}
	beforeEach={page('mistakes', { mine: 0, others: 3, puzzles: 0, solved: 0 })}
	play={async ({ canvasElement }) => {
		const link = await within(canvasElement).findByRole('link', { name: 'Open your profile' });
		await expect(link).toHaveAttribute('href', '/settings/profile');
	}}
/>

<Story
	name="No clear mistake"
	globals={desktop}
	template={whole}
	beforeEach={page('mistakes', { mine: 2, puzzles: 0, solved: 0 })}
	play={async ({ canvasElement }) => {
		await expect(await within(canvasElement).findByText(/Review some more of them\.$/)).toBeVisible();
	}}
/>
