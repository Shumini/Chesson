<!-- The ways to a game on screens that have nothing to show without one: Today, and Analyze before anything is on its
     board. `mock-analysis.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
	import { openGame } from '#lib/analyze/actions.ts';
	import { Analyze } from '#lib/analyze/analyze.svelte.ts';
	import AnalyzeScreen from '#lib/analyze/AnalyzeScreen.svelte';
	import type { GameDto_Serialize as Game } from '#lib/bindings.ts';
	import LatestGames from '#lib/library/LatestGames.svelte';
	import TodayPage from '../routes/+page.svelte';
	import { mockAnalysis } from './mock-analysis.ts';
	import { SIDE_LINES } from './studies.ts';

	interface Args {
		games: Game[] | null;
		error?: string;
	}

	const game = (id: number, more: Partial<Game>): Game => ({
		id,
		source: 'lichess',
		white: 'Anna Lindqvist',
		black: 'Marek Dvorak',
		whiteElo: 1500,
		blackElo: 1480,
		result: '1-0',
		speed: 'blitz',
		timeControl: '180+2',
		playedOn: '2026-12-20',
		moves: 34,
		mySide: 'white',
		outcome: 'won',
		excluded: false,
		eco: 'C60',
		opening: 'Ruy Lopez',
		whiteAccuracy: null,
		blackAccuracy: null,
		...more
	});
	const games = [
		game(1, {}),
		game(2, {
			mySide: 'black',
			outcome: 'lost',
			white: 'van der Berg, Willem-Alexander Johannes',
			playedOn: null
		}),
		game(3, { mySide: null, outcome: null, result: '1/2-1/2' })
	];

	const onopen = fn();
	const onimport = fn();
	const onretry = fn();

	const { Story } = defineMeta({
		title: 'Library/Latest games',
		parameters: {
			layout: 'fullscreen',
			viewport: {
				options: {
					desktop: { name: 'Desktop', styles: { width: '1184px', height: '772px' } },
					phone: { name: 'Phone', styles: { width: '360px', height: '640px' } }
				}
			}
		}
	});
	const desktop = { viewport: { value: 'desktop' } };
	const phone = { viewport: { value: 'phone' } };
</script>

{#snippet analyze({ games, error }: Args)}
	<div class="h-screen bg-background">
		<AnalyzeScreen analyze={new Analyze()}>
			{#snippet start()}<LatestGames {games} {error} {onopen} {onimport} {onretry} />{/snippet}
		</AnalyzeScreen>
	</div>
{/snippet}

{#snippet opening()}
	{@const study = new Analyze()}
	<div class="h-screen bg-background">
		<AnalyzeScreen analyze={study}>
			{#snippet start()}
				<LatestGames {games} onopen={(game) => void openGame(study, game)} {onimport} {onretry} />
			{/snippet}
		</AnalyzeScreen>
	</div>
{/snippet}

{#snippet today()}
	<div class="h-screen bg-background"><TodayPage /></div>
{/snippet}

<!-- Verifies: FR-APP-06, FR-ACC-05 -->
<Story
	name="Analyze with games"
	args={{ games } as Args}
	globals={desktop}
	template={analyze}
	beforeEach={() => mockAnalysis()}
	play={async ({ canvasElement }) => {
		onopen.mockClear();
		const canvas = within(canvasElement);
		const section = within(canvas.getByRole('region', { name: 'Go through one of your games' }));
		const cards = section.getAllByRole('listitem');
		await expect(cards[0]).toHaveTextContent(/Marek Dvorak.*20 Dec 2026.*Won/);
		await expect(cards[1]).toHaveTextContent(/van der Berg.*Lost/);
		await expect(cards[2]).toHaveTextContent(/Anna Lindqvist – Marek Dvorak.*½–½/);
		await userEvent.keyboard('{Tab}');
		const button = within(cards[1]!).getByRole('button');
		const unfocused = getComputedStyle(button).boxShadow;
		button.focus();
		await expect(button).toHaveFocus();
		await waitFor(() => expect(getComputedStyle(button).boxShadow).not.toBe(unfocused));
		await userEvent.keyboard('{Enter}');
		await expect(onopen).toHaveBeenCalledWith(games[1]);
		await expect(section.getByRole('link', { name: 'All games' })).toHaveAttribute('href', '/history');
	}}
/>

<Story
	name="Analyze with games, phone"
	args={{ games } as Args}
	globals={phone}
	template={analyze}
	beforeEach={() => mockAnalysis()}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="Analyze without games"
	args={{ games: [] } as Args}
	globals={desktop}
	template={analyze}
	beforeEach={() => mockAnalysis()}
	play={async ({ canvasElement }) => {
		onimport.mockClear();
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Import games' }));
		await expect(onimport).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Analyze with a library that can't be read"
	args={{ games: null, error: 'The library file is damaged.' } as Args}
	globals={desktop}
	template={analyze}
	beforeEach={() => mockAnalysis()}
	play={async ({ canvasElement }) => {
		onretry.mockClear();
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('alert')).toHaveTextContent('The library file is damaged.');
		await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
		await expect(onretry).toHaveBeenCalledOnce();
	}}
/>

<!-- With the keyboard, the names of the players take the focus from the button that is gone. -->
<!-- Verifies: NFR-A11Y-02 -->
<Story
	name="Opening a game"
	globals={desktop}
	template={opening}
	beforeEach={() =>
		mockAnalysis({
			change: () => ({
				kind: 'changed',
				study: { ...SIDE_LINES, white: 'Anna Lindqvist', black: 'Marek Dvorak' },
				at: 0,
				hasCutLines: false
			})
		})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		canvas.getByRole('button', { name: /van der Berg/ }).focus();
		await userEvent.keyboard('{Enter}');
		await waitFor(() =>
			expect(canvas.getByRole('heading', { name: 'Anna Lindqvist – Marek Dvorak' })).toHaveFocus()
		);
		// The player had Black.
		await waitFor(() => expect(canvasElement.querySelector('.orientation-black')).not.toBeNull());
	}}
/>

<!-- They give way to the moves. -->
<Story
	name="Analyze with a game on the board"
	args={{ games } as Args}
	globals={desktop}
	template={analyze}
	beforeEach={() => mockAnalysis({ study: SIDE_LINES })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('list', { name: 'Moves' });
		await expect(canvas.queryByRole('region', { name: 'Go through one of your games' })).toBeNull();
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="Today with games"
	globals={desktop}
	template={today}
	beforeEach={() => mockAnalysis({ games })}
	play={async ({ canvasElement }) => {
		const link = await within(canvasElement).findByRole('link', { name: 'See your games' });
		await expect(link).toHaveAttribute('href', '/history');
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="Today without games"
	globals={desktop}
	template={today}
	beforeEach={() => mockAnalysis()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByRole('button', { name: 'Import games' })).toBeVisible();
		await expect(canvas.queryByRole('link', { name: 'See your games' })).toBeNull();
	}}
/>
