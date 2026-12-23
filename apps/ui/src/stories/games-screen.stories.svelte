<!-- The games of the Review screen, read from a library that the story makes up. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import type {
		GameDto_Serialize as Game,
		GamePageDto_Serialize as GamePage,
		GameQueryDto_Serialize as GameQuery,
		ImportStateDto_Serialize as ImportState
	} from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { GameList } from '#lib/library/games.svelte.ts';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import { animationsSettled } from './helpers.ts';

	interface Args {
		width: number;
		height: number;
		read: (query: GameQuery) => Promise<GamePage>;
		importState?: ImportState;
	}

	const PLAYERS = ['Anna Lindqvist', 'Marek Dvorak', 'van der Berg, Willem-Alexander Johannes', '?'];
	const RESULTS = ['1-0', '0-1', '1/2-1/2', '*'];
	const TIMES = [
		{ speed: 'blitz', timeControl: '180+2' },
		{ speed: 'classical', timeControl: '40/7200:3600' },
		{ speed: 'daily', timeControl: '1/86400' },
		{ speed: null, timeControl: null }
	] as const;

	function game(id: number): Game {
		return {
			id,
			source: 'pgn',
			white: PLAYERS[id % 4]!,
			black: PLAYERS[(id + 1) % 4]!,
			whiteElo: id % 3 === 0 ? null : 1500 + (id % 400),
			blackElo: 1480 + (id % 300),
			result: RESULTS[id % 4]!,
			...TIMES[id % 4]!,
			playedOn: id % 9 === 8 ? null : new Date(Date.UTC(2026, 11, 20 - id)).toISOString().slice(0, 10),
			moves: 12 + (id % 60),
			mySide: id % 4 === 0 ? 'white' : id % 4 === 3 ? 'black' : null,
			excluded: id === 2,
			eco: id % 4 === 3 ? null : 'C60',
			opening: id % 4 === 3 ? null : 'Ruy Lopez: Morphy Defense, Anderssen Variation',
			whiteAccuracy: id % 2 === 0 ? 81.6 : null,
			blackAccuracy: id % 2 === 0 ? 74.2 : null
		};
	}

	/** A library of this many games. A player filter matches nothing. */
	const library =
		(total: number) =>
		async ({ player, ascending, offset, limit }: GameQuery): Promise<GamePage> => {
			if (player !== '') return { total: 0, games: [] };
			const length = Math.max(0, Math.min(limit, total - offset));
			const row = (i: number) => (ascending ? total - 1 - offset - i : offset + i);
			return { total, games: Array.from({ length }, (_, i) => game(row(i))) };
		};

	/** One game for each way it can end for the player, one of other people, and one of each kind of time control. */
	const endings: Game[] = (
		[
			['white', '1-0', 'bullet', '60'],
			['black', '1-0', 'blitz', '180+2'],
			['white', '1/2-1/2', 'rapid', '600'],
			['black', '*', 'classical', '40/7200:3600'],
			[null, '0-1', 'daily', '1/86400']
		] as const
	).map(([mySide, result, speed, timeControl], id) => ({
		...game(0),
		id,
		source: ['chesscom', 'lichess', 'pgn'][id % 3]!,
		mySide,
		result,
		speed,
		timeControl
	}));
	/** A position that the player set up and saved. */
	endings.push({
		...endings[4]!,
		id: 5,
		source: 'analysis',
		white: '?',
		black: '?',
		whiteElo: null,
		blackElo: null,
		result: '*',
		speed: null,
		timeControl: null
	});

	const onimport = fn();
	const onopen = fn();
	const onanalyse = fn();
	const onexclude = fn();
	const ondelete = fn();
	const windows = { small: { width: 960, height: 640 }, phone: { width: 360, height: 640 } };

	const kept = new GameList(library(300));
	let away = $state(false);

	const { Story } = defineMeta({
		title: 'Library/Games',
		parameters: { layout: 'fullscreen' }
	});

	/** The cards of the games in view, once their games have been read. */
	async function loadedCards(canvasElement: HTMLElement): Promise<HTMLElement[]> {
		const list = await within(canvasElement).findByRole('list', { name: 'Games' });
		await waitFor(() => {
			void expect(within(list).queryByText('Loading')).toBeNull();
			void expect(within(list).getAllByRole('listitem').length).toBeGreaterThan(0);
		});
		return within(list).getAllByRole('listitem');
	}
</script>

{#snippet app({ width, height, read, importState = { kind: 'idle' } }: Args)}
	<div style:width="{width}px" style:height="{height}px" class="bg-background">
		<GamesScreen
			list={new GameList(read)}
			{importState}
			{onimport}
			{onopen}
			{onanalyse}
			{onexclude}
			{ondelete}
		/>
	</div>
{/snippet}

{#snippet again()}
	<Button onclick={() => (away = !away)}>Another screen</Button>
	{#if !away}
		<div style:width="960px" style:height="600px" class="bg-background">
			<GamesScreen
				list={kept}
				importState={{ kind: 'idle' }}
				{onimport}
				{onopen}
				{onanalyse}
				{onexclude}
				{ondelete}
			/>
		</div>
	{/if}
{/snippet}

<!-- Verifies: FR-DB-01 -->
<Story
	name="Large library"
	args={{ ...windows.small, read: library(50_000) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const cards = await loadedCards(canvasElement);
		await expect(cards[0]).toHaveTextContent(
			/Blitz.*3\+2.*You.*Marek Dvorak.*1480.*Won.*1–0.*20 Dec 2026.*12 moves.*PGN/
		);
		// Only what is in view is in the page.
		await expect(cards.length).toBeLessThan(30);
		await expect(cards[0]).toHaveAttribute('aria-setsize', '50000');

		const viewport = within(canvasElement).getByRole('region', { name: 'Games list' });
		viewport.scrollTop = viewport.scrollHeight;
		await waitFor(async () =>
			expect((await loadedCards(canvasElement)).at(-1)).toHaveAttribute('aria-posinset', '50000')
		);

		// Another order starts at the top. The menu stays open, to turn the order round as well.
		const sort = (by: string) => within(canvasElement).findByRole('button', { name: `Sort by: ${by}` });
		await userEvent.click(await sort('Date Newest first'));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'White' }));
		await expect(await sort('White A to Z')).toBeVisible();
		await waitFor(() => expect(viewport.scrollTop).toBe(0));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'Z to A' }));
		await expect(await sort('White Z to A')).toBeVisible();
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await loadedCards(canvasElement);
	}}
/>

<!-- The words and the shapes say what the colours say (FR-ACC-05). -->
<!-- Verifies: FR-ACC-05 -->
<Story
	name="Results and time controls"
	args={{ ...windows.small, read: async () => ({ total: endings.length, games: endings }) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const cards = await loadedCards(canvasElement);
		const outcome = (card: number) => within(cards[card]!).queryByText(/^(Won|Lost|Drawn)$/);
		await expect(outcome(0)).toHaveTextContent('Won');
		await expect(outcome(1)).toHaveTextContent('Lost');
		await expect(outcome(2)).toHaveTextContent('Drawn');
		const colour = (card: number) =>
			getComputedStyle(cards[card]!.querySelector('[data-slot="game-card"]')!).backgroundColor;
		await expect(new Set([0, 1, 2, 4].map(colour)).size).toBe(4);
		// No result yet, and a game of other people.
		await expect(outcome(3)).toBeNull();
		await expect(cards[3]).toHaveTextContent('No result');
		await expect(outcome(4)).toBeNull();
		await expect(within(cards[4]!).getByText('Marek Dvorak')).toHaveClass('font-semibold');

		await expect(within(cards[5]!).getByText('Saved analysis')).toBeVisible();
		await expect(cards[5]).not.toHaveTextContent('Unknown');

		// The kind of time control is in words only where there is no time to show.
		await expect(within(cards[1]!).getByText('Blitz')).toHaveClass('sr-only');
		await expect(within(cards[3]!).getByText('Classical')).not.toHaveClass('sr-only');
	}}
/>

<!-- Verifies: FR-IMP-10, FR-DB-01, FR-DB-06 -->
<Story
	name="Actions for a game"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		for (const action of [onopen, onanalyse, onexclude, ondelete]) action.mockClear();
		const cards = await loadedCards(canvasElement);
		// The player's own name is "You", with the name itself on hover.
		await expect(within(cards[0]!).getByText('You')).toBeVisible();
		await expect(
			within(cards[0]!).getByTitle(/^Anna Lindqvist – Marek Dvorak\s+Ruy Lopez: .+\s+Blitz$/)
		).toBeVisible();
		await expect(cards[2]).toHaveTextContent('Left out of statistics');

		const choose = async (card: number, name: string) => {
			const button = within(cards[card]!).getByRole('button', { name: /^Actions for/ });
			button.focus();
			await userEvent.keyboard('{Enter}');
			await userEvent.click(await screen.findByRole('menuitem', { name }));
			await waitFor(() => expect(button).toHaveFocus());
			await animationsSettled(document.body);
		};
		await choose(1, 'Open in Analyze');
		await expect(onanalyse).toHaveBeenCalledWith(game(1));
		// The card itself opens the review, with the keyboard and with a press on it.
		within(cards[3]!)
			.getByRole('button', { name: /^Review/ })
			.focus();
		await userEvent.keyboard('{Enter}');
		await expect(onopen).toHaveBeenLastCalledWith(game(3));
		await userEvent.click(within(cards[0]!).getByRole('button', { name: /^Review/ }));
		await expect(onopen).toHaveBeenLastCalledWith(game(0));
		await expect(onopen).toHaveBeenCalledTimes(2);
		// What looks like a button on the card belongs to it.
		const label = within(cards[0]!).getByText('Review');
		const { left, top, width, height } = label.getBoundingClientRect();
		await expect(document.elementFromPoint(left + width / 2, top + height / 2)).toHaveAccessibleName(
			'Review Anna Lindqvist – Marek Dvorak'
		);
		// How accurate both players were, once the game is reviewed (FR-DB-01).
		await expect(within(cards[0]!).getByText('82%')).toBeVisible();
		await expect(cards[0]).toHaveTextContent(/Accuracy 82%.*Accuracy 74%/);
		await expect(cards[1]).not.toHaveTextContent('Accuracy');
		await choose(1, 'Leave out of statistics');
		await expect(onexclude).toHaveBeenCalledWith(game(1), true);
		await choose(2, 'Count in statistics');
		await expect(onexclude).toHaveBeenCalledWith(game(2), false);
		await choose(1, 'Delete');
		await expect(ondelete).toHaveBeenCalledWith(game(1));
	}}
/>

<Story
	name="Phone"
	args={{ ...windows.phone, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const cards = await loadedCards(canvasElement);
		const viewport = within(canvasElement).getByRole('region', { name: 'Games list' });
		await expect(viewport.scrollWidth).toBe(viewport.clientWidth);
		// The ratings show here too. A game without them has nothing in their place.
		await expect(within(cards[1]!).getByText('1501')).toBeVisible();
		await expect(within(cards[1]!).getByText('1481')).toBeVisible();
		await expect(within(cards[3]!).getByText('1483')).toBeVisible();
		await expect(cards[3]).not.toHaveTextContent(/null|1503/);
	}}
/>

<Story
	name="Another width"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		const viewport = within(canvasElement).getByRole('region', { name: 'Games list' });
		viewport.scrollTop = 100 * viewport.querySelector<HTMLElement>('[role="listitem"]')!.offsetHeight;
		const top = () => {
			const { top } = viewport.getBoundingClientRect();
			const cards = [...viewport.querySelectorAll('[role="listitem"]')];
			return cards
				.find((card) => card.getBoundingClientRect().bottom > top + 8)
				?.getAttribute('aria-posinset');
		};
		await waitFor(() => expect(top()).toBe('101'));
		// The cards are taller in a narrow window. The game at the top stays there.
		const app = canvasElement.querySelector<HTMLElement>('.bg-background')!;
		app.style.width = '600px';
		await waitFor(() => expect(viewport.scrollTop).toBeGreaterThan(100 * 120));
		await waitFor(() => expect(top()).toBe('101'));
		app.style.width = '960px';
		await waitFor(() => expect(viewport.scrollTop).toBeLessThan(100 * 120));
		await waitFor(() => expect(top()).toBe('101'));
	}}
/>

<!-- The player looks at another screen, such as the game in Analyze, and comes back. -->
<Story
	name="Back on the screen"
	template={again}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const list = () => canvas.getByRole('region', { name: 'Games list' });
		await loadedCards(canvasElement);
		list().scrollTop = 5000;
		await waitFor(() => expect(kept.top).toBeGreaterThan(40));
		await userEvent.click(canvas.getByRole('button', { name: 'Another screen' }));
		await expect(canvas.queryByRole('region')).toBeNull();
		await userEvent.click(canvas.getByRole('button', { name: 'Another screen' }));
		await waitFor(() => expect(list().scrollTop).toBe(5000));
		await loadedCards(canvasElement);
	}}
/>

<!-- Verifies: FR-DB-01 -->
<Story
	name="Filter by time control"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		await userEvent.click(within(canvasElement).getByRole('button', { name: /Time control/ }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'Rapid' }));
		await animationsSettled(document.body);
		await expect(
			await within(canvasElement).findByRole('button', { name: 'Time control: Rapid' })
		).toBeVisible();
	}}
/>

<Story
	name="Filtered to nothing"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		const player = within(canvasElement).getByRole('searchbox', { name: 'Player' });
		await userEvent.type(player, 'nobody');
		await userEvent.click(await within(canvasElement).findByRole('button', { name: 'Clear filters' }));
		await loadedCards(canvasElement);
		await expect(player).toHaveValue('');
		await userEvent.type(player, 'nobody');
		await expect(await within(canvasElement).findByText('No games match these filters.')).toBeVisible();
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="Empty"
	args={{ ...windows.small, read: library(0) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		onimport.mockClear();
		await userEvent.click(await within(canvasElement).findByRole('button', { name: 'Import games' }));
		await expect(onimport).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Loading"
	args={{ ...windows.small, read: () => new Promise(() => {}) } as Args}
	template={app}
	play={({ canvasElement }) =>
		expect(within(canvasElement).getByRole('status')).toHaveTextContent('Loading your games')}
/>

<Story
	name="Error"
	args={{
		...windows.small,
		read: () => Promise.reject({ kind: 'library', message: 'The library file is damaged.' })
	} as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await expect(await within(canvasElement).findByText('The library file is damaged.')).toBeVisible();
		await expect(within(canvasElement).getByRole('button', { name: 'Try again' })).toBeVisible();
	}}
/>

<Story
	name="While importing"
	args={{
		...windows.small,
		read: library(300),
		importState: {
			kind: 'importing',
			offer: { names: ['club.pgn'], fileCount: 1, games: 1000, regulars: [], unreadable: [] },
			totals: { read: 620, stored: 620, continued: 0, alreadyPresent: 0, variants: 0, broken: 0 }
		}
	} as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		await expect(within(canvasElement).getByRole('button', { name: 'Importing, 62%' })).toBeVisible();
	}}
/>
