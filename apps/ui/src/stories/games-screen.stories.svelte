<!-- The games of the History screen, read from a library that the story makes up. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import type {
		GameDto_Serialize as Game,
		GamePageDto_Serialize as GamePage,
		GameQueryDto_Serialize as GameQuery,
		ImportStateDto_Serialize as ImportState
	} from '#lib/bindings.ts';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { GameList } from '#lib/library/games.svelte.ts';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ReviewDialog from '#lib/review/ReviewDialog.svelte';
	import { animationsSettled } from './helpers.ts';
	import { MANY_CHOICES } from './mock-analysis.ts';
	import { mockLibrary } from './mock-library.ts';

	interface Args {
		width: number;
		height: number;
		read: (query: GameQuery) => Promise<GamePage>;
		importState?: ImportState;
		lastReview?: Game;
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
			outcome: id % 4 === 0 ? 'won' : null,
			excluded: id === 2,
			eco: id % 4 === 3 ? null : 'C60',
			opening: id % 4 === 3 ? null : 'Ruy Lopez: Morphy Defense, Anderssen Variation',
			whiteAccuracy: id % 2 === 0 ? 81.6 : null,
			blackAccuracy: id % 2 === 0 ? 74.2 : null
		};
	}

	const library = (total: number) => mockLibrary(Array.from({ length: total }, (_, id) => game(id)));

	/** One game for each way it can end for the player, one of other people, and one of each kind of time control. */
	const endings: Game[] = (
		[
			['white', '1-0', 'won', 'bullet', '60'],
			['black', '1-0', 'lost', 'blitz', '180+2'],
			['white', '1/2-1/2', 'drawn', 'rapid', '600'],
			['black', '*', null, 'classical', '40/7200:3600'],
			[null, '0-1', null, 'daily', '1/86400']
		] as const
	).map(([mySide, result, outcome, speed, timeControl], id) => ({
		...game(0),
		id,
		source: ['chesscom', 'lichess', 'pgn'][id % 3]!,
		mySide,
		result,
		outcome,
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
	const onback = fn();
	const onreviewall = fn();
	const onanalyse = fn();
	const onexclude = fn();
	const ondelete = fn();
	const windows = { small: { width: 960, height: 640 }, phone: { width: 360, height: 640 } };

	const kept = new GameList(library(300));
	let away = $state(false);

	const chosen = new GameList(library(1156));
	let asking = $state(false);
	const onstart = fn(async () => chosen.selection.stop());
	/** Not in `beforeEach`, which Storybook also runs after the play function. */
	function startAgain() {
		asking = false;
		chosen.selection.stop();
		chosen.clearFilters();
	}

	/** Games of the player with both colours, and two of other people. */
	const mixed = mockLibrary(
		(
			[
				['white', '1-0', 'won', 'blitz', '180+2'],
				['black', '1-0', 'lost', 'blitz', '180'],
				['black', '0-1', 'won', 'rapid', '600+5'],
				['white', '0-1', 'lost', 'blitz', '180+2'],
				['white', '1/2-1/2', 'drawn', 'rapid', '600'],
				['black', '0-1', 'won', 'blitz', '180+2'],
				['white', '*', null, 'daily', '1/86400'],
				[null, '1-0', null, 'classical', '40/7200:3600'],
				[null, '1/2-1/2', null, 'classical', '1800+20']
			] as const
		).map(([mySide, result, outcome, speed, timeControl], id) => ({
			...game(0),
			id,
			mySide,
			result,
			outcome,
			speed,
			timeControl
		}))
	);

	/** A collection of other people's games. */
	const others = mockLibrary(
		Array.from({ length: 40 }, (_, id) => ({ ...game(id), mySide: null, outcome: null }))
	);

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

{#snippet app({ width, height, read, importState = { kind: 'idle' }, lastReview }: Args)}
	<div style:width="{width}px" style:height="{height}px" class="bg-background">
		<GamesScreen
			list={new GameList(read)}
			{importState}
			{lastReview}
			{onback}
			{onimport}
			{onopen}
			{onreviewall}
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
				{onreviewall}
				{onanalyse}
				{onexclude}
				{ondelete}
			/>
		</div>
	{/if}
{/snippet}

{#snippet choosing({ width, height }: Args)}
	<div style:width="{width}px" style:height="{height}px" class="bg-background">
		<GamesScreen
			list={chosen}
			importState={{ kind: 'idle' }}
			{onimport}
			{onopen}
			onreviewall={(selection) => {
				onreviewall(selection);
				asking = true;
			}}
			{onanalyse}
			{onexclude}
			{ondelete}
		/>
	</div>
	<ReviewDialog
		bind:open={asking}
		title={m.review_many_title()}
		about={m.review_many_about({ app: APP_NAME })}
		none={m.review_many_none()}
		choices={MANY_CHOICES}
		{onstart}
	/>
{/snippet}

<!-- Verifies: FR-REV-11, UF-11 -->
<Story
	name="Choosing games"
	args={{ ...windows.small, read: library(1156) } as Args}
	template={choosing}
	play={async ({ canvasElement }) => {
		startAgain();
		await loadedCards(canvasElement);
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Select' }));
		const bar = canvas.getByRole('group', { name: 'Select games' });
		await expect(within(bar).getByRole('button', { name: 'Analyze…' })).toBeDisabled();
		// A press on a game chooses it, and doesn't open it.
		const boxes = canvas.getAllByRole('checkbox');
		await expect(boxes[0]).toHaveAccessibleName('Select Anna Lindqvist – Marek Dvorak');
		await userEvent.click(boxes[0]!);
		boxes[2]!.focus();
		await userEvent.keyboard(' ');
		await expect(onopen).not.toHaveBeenCalled();
		await expect(within(bar).getByRole('status')).toHaveTextContent('2 games selected');

		await userEvent.click(within(bar).getByRole('button', { name: 'Select all 1,156' }));
		await userEvent.click(boxes[1]!);
		await expect(within(bar).getByRole('status')).toHaveTextContent('1,155 games selected');
		await expect(boxes[1]).not.toBeChecked();
		await expect(boxes[2]).toBeChecked();
	}}
/>

<!-- Verifies: FR-REV-11, UF-11 -->
<Story
	name="Analyzing the chosen games"
	args={{ ...windows.small, read: library(1156) } as Args}
	template={choosing}
	play={async ({ canvasElement }) => {
		startAgain();
		await loadedCards(canvasElement);
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Select' }));
		// Escape goes back.
		await userEvent.keyboard('{Escape}');
		await expect(canvas.queryByRole('group', { name: 'Select games' })).toBeNull();
		await expect(canvas.getByRole('heading', { name: 'History' })).toHaveFocus();

		await userEvent.click(canvas.getByRole('button', { name: 'Select' }));
		await userEvent.type(canvas.getByRole('searchbox', { name: 'Find a player' }), 'dvorak');
		await loadedCards(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Select all 578' }));
		await userEvent.click(canvas.getByRole('button', { name: 'Analyze…' }));
		await expect(onreviewall).toHaveBeenCalledWith({
			kind: 'matching',
			filter: { player: 'dvorak', speed: null, pace: null, outcome: null },
			except: []
		});
		const dialog = within(await screen.findByRole('dialog', { name: 'Analyze games' }));
		const quick = dialog.getByRole('radio', { name: 'Quick review' });
		await expect(quick).toBeChecked();
		await expect(quick).toHaveAccessibleDescription('1,112 games, about 28 minutes');
		await userEvent.click(dialog.getByRole('radio', { name: 'Depth 20' }));
		await userEvent.click(dialog.getByRole('button', { name: 'Start' }));
		await expect(onstart).toHaveBeenCalledWith({ kind: 'depth', value: 20 });
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await expect(canvas.queryByRole('group', { name: 'Select games' })).toBeNull();
		await expect(canvas.getByRole('heading', { name: 'History' })).toHaveFocus();
	}}
/>

<Story
	name="Choosing games on a phone"
	args={{ ...windows.phone, read: library(1156) } as Args}
	template={choosing}
	play={async ({ canvasElement }) => {
		startAgain();
		await loadedCards(canvasElement);
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Select' }));
		await userEvent.click(canvas.getAllByRole('checkbox')[0]!);
		await expect(canvas.getByRole('group', { name: 'Select games' })).toBeVisible();
	}}
/>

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

		// Another order starts at the top.
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Sort by: Date' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'White' }));
		await expect(await canvas.findByRole('button', { name: 'Sort by: White' })).toBeVisible();
		await waitFor(() => expect(viewport.scrollTop).toBe(0));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await loadedCards(canvasElement);
	}}
/>

<!-- Verifies: FR-REV-25 -->
<Story
	name="Way back to the last review"
	args={{ ...windows.small, read: mixed, lastReview: game(4) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		const last = within(canvasElement).getByRole('region', { name: 'Last reviewed' });
		await expect(last).toHaveTextContent(/Anna Lindqvist – Marek Dvorak.*1–0.*16 Dec 2026/);
		await userEvent.click(within(last).getByRole('button', { name: 'Back to review' }));
		await expect(onback).toHaveBeenCalledWith(game(4));
	}}
/>

<Story
	name="Way back to the last review, phone"
	args={{ ...windows.phone, read: mixed, lastReview: game(2) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedCards(canvasElement);
		const last = within(canvasElement).getByRole('region', { name: 'Last reviewed' });
		await expect(last.scrollWidth).toBeLessThanOrEqual(last.clientWidth);
	}}
/>

<!-- Each order is in the menu once, and the arrow beside it turns it round. -->
<!-- Verifies: FR-DB-01 -->
<Story
	name="Sort"
	args={{ ...windows.small, read: mixed } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const first = async () => (await loadedCards(canvasElement))[0]!;
		await expect(await first()).toHaveTextContent('Won');
		await userEvent.click(canvas.getByRole('button', { name: 'Sort by: Date' }));
		const options = (await screen.findAllByRole('menuitemradio')).map((option) => option.textContent.trim());
		await expect(options).toEqual([
			'Date',
			'White',
			'Black',
			'Result',
			'Time control',
			'Opening',
			'Accuracy'
		]);
		await userEvent.keyboard('{Escape}');
		await animationsSettled(document.body);
		const arrow = (now: string) => canvas.getByRole('button', { name: `${now}. Turn the order round.` });
		await userEvent.click(arrow('Newest first'));
		await expect(arrow('Oldest first')).toHaveFocus();
		await waitFor(async () => expect(await first()).not.toHaveTextContent('Won'));
		await userEvent.keyboard('{Enter}');
		await waitFor(async () => expect(await first()).toHaveTextContent('Won'));
		await expect(arrow('Newest first')).toBeVisible();
	}}
/>

<!-- The words and the shapes say what the colours say (FR-ACC-05). -->
<!-- Verifies: FR-ACC-05 -->
<Story
	name="Results and time controls"
	args={{ ...windows.small, read: mockLibrary(endings) } as Args}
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

<!-- Verifies: FR-DB-01, FR-ACC-05 -->
<Story
	name="Filter by your result"
	args={{ ...windows.small, read: mixed } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		const results = canvas.getByRole('radiogroup', { name: 'Result' });
		const choice = (name: string) => within(results).getByRole('radio', { name });
		await expect(choice('All')).toBeChecked();
		// Wins with White and with Black, and nothing else.
		await userEvent.click(choice('Won'));
		await expect(choice('Won')).toBeChecked();
		await expect(await canvas.findByText('3 of 9 games')).toBeVisible();
		const words = async () =>
			(await loadedCards(canvasElement)).map(
				(card) => within(card).queryByText(/^(Won|Lost|Drawn)$/)?.textContent
			);
		await expect(await words()).toEqual(['Won', 'Won', 'Won']);
		// Another result takes the place of the first one. The arrow keys choose too.
		await userEvent.keyboard('{ArrowRight}{ArrowRight}');
		await expect(choice('Lost')).toHaveFocus();
		await expect(choice('Lost')).toBeChecked();
		await expect(await canvas.findByText('2 of 9 games')).toBeVisible();
		await expect(await words()).toEqual(['Lost', 'Lost']);
		await userEvent.click(canvas.getByRole('button', { name: 'Clear filters' }));
		await expect(await canvas.findByText('9 games')).toBeVisible();
		await expect(canvas.getByRole('heading', { name: 'History' })).toHaveFocus();
		await expect(choice('All')).toBeChecked();
	}}
/>

<!-- A kind of time control, or one exact time in it with the seconds that each move adds. -->
<!-- Verifies: FR-DB-01 -->
<Story
	name="Filter by time control"
	args={{ ...windows.small, read: mixed } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		const choose = async (now: string, name: string) => {
			await userEvent.click(canvas.getByRole('button', { name: `Time control: ${now}` }));
			await userEvent.click(await screen.findByRole('menuitemradio', { name }));
			await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		};
		await choose('Any time', 'Blitz 4');
		await expect(await canvas.findByText('4 of 9 games')).toBeVisible();
		await choose('Blitz', '3+2');
		await expect(await canvas.findByText('3 of 9 games')).toBeVisible();
		for (const card of await loadedCards(canvasElement)) await expect(card).toHaveTextContent('3+2');
		// The same time without added seconds is another choice.
		await choose('Blitz 3+2', '3+0');
		await expect(await canvas.findByText('1 of 9 games')).toBeVisible();

		// The menu tells how many games there are with the chosen result. Where there are none, there is nothing to press.
		await userEvent.click(canvas.getByRole('radio', { name: 'Lost' }));
		await expect(canvas.getByRole('radio', { name: 'Won' })).toBeDisabled();
		await userEvent.click(canvas.getByRole('button', { name: 'Time control: Blitz 3+0' }));
		const option = (name: string) => screen.findByRole('menuitemradio', { name });
		await expect(await option('3+0')).toBeChecked();
		await expect(await option('Blitz 2')).not.toHaveAttribute('aria-disabled', 'true');
		await expect(await option('Rapid 0')).toHaveAttribute('aria-disabled', 'true');
		await expect(await option('10+5')).toHaveAttribute('aria-disabled', 'true');
		// The library has no bullet, and a time with stages has no choice of its own.
		await expect(screen.queryByRole('menuitemradio', { name: /^Bullet/ })).toBeNull();
		await expect(screen.getAllByRole('menuitemradio', { name: /\+/ })).toHaveLength(5);
		await userEvent.click(await option('Any time 2'));
		await expect(await canvas.findByText('2 of 9 games')).toBeVisible();
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());

		// Even where nothing is left, both filters can be lifted.
		await userEvent.type(canvas.getByRole('searchbox', { name: 'Find a player' }), 'nobody');
		await expect(await canvas.findByText('0 of 9 games')).toBeVisible();
		await expect(canvas.getByRole('radio', { name: 'All' })).toBeEnabled();
		await userEvent.click(canvas.getByRole('button', { name: 'Time control: Any time' }));
		await expect(await option('Any time 0')).not.toHaveAttribute('aria-disabled', 'true');
		await animationsSettled(document.body);
	}}
/>

<!-- Everything that changes the list stands in the row of the heading. -->
<Story
	name="Wide window"
	args={{ width: 1200, height: 640, read: mixed } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		const { top, bottom } = canvasElement.querySelector('header')!.getBoundingClientRect();
		for (const control of [
			canvas.getByRole('radiogroup', { name: 'Result' }),
			...within(canvasElement.querySelector('header')!).getAllByRole('button'),
			canvas.getByRole('searchbox')
		]) {
			const box = control.getBoundingClientRect();
			const middle = (box.top + box.bottom) / 2;
			await expect(Math.abs(middle - (top + bottom) / 2)).toBeLessThan(8);
		}
	}}
/>

<!-- Verifies: FR-DB-01 -->
<Story
	name="Filters on a phone"
	args={{ ...windows.phone, read: mixed } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Time control: Any time' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '10+5' }));
		await expect(await canvas.findByRole('button', { name: 'Time control: Rapid 10+5' })).toBeVisible();
		await expect(await canvas.findByText('1 of 9 games')).toBeVisible();
		const app = canvasElement.querySelector<HTMLElement>('.bg-background')!;
		await expect(app.scrollWidth).toBe(app.clientWidth);
		await animationsSettled(document.body);
	}}
/>

<!-- Until Chesson knows which player the user is, nobody won or lost. The screen says what to do (FR-APP-06). -->
<!-- Verifies: FR-APP-06, FR-IMP-10 -->
<Story
	name="Games of other people"
	args={{ ...windows.small, read: others } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		await expect(canvas.queryByRole('radiogroup', { name: 'Result' })).toBeNull();
		await expect(canvas.getByRole('link', { name: `Tell ${APP_NAME} your name` })).toHaveAttribute(
			'href',
			'/settings/profile'
		);
		await expect(canvas.getByRole('button', { name: 'Time control: Any time' })).toBeVisible();
		// The order by result goes by the colours then, and says so.
		await userEvent.click(canvas.getByRole('button', { name: 'Sort by: Date' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'Result' }));
		await expect(await canvas.findByRole('button', { name: /^White’s wins first/ })).toBeVisible();
		await animationsSettled(document.body);
	}}
/>

<Story
	name="Filtered to nothing"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await loadedCards(canvasElement);
		const player = canvas.getByRole('searchbox', { name: 'Find a player' });
		await userEvent.type(player, 'nobody');
		await expect(await canvas.findByText('No games match these filters.')).toBeVisible();
		await userEvent.click(canvas.getByRole('button', { name: 'Clear filters' }));
		await loadedCards(canvasElement);
		await expect(player).toHaveValue('');
		await userEvent.type(player, 'nobody');
		await expect(await canvas.findByText('0 of 300 games')).toBeVisible();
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
