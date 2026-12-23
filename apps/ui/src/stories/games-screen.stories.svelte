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
			excluded: id === 2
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

	const onimport = fn();
	const onanalyse = fn();
	const onexclude = fn();
	const ondelete = fn();
	const windows = { small: { width: 960, height: 640 }, phone: { width: 360, height: 640 } };

	const { Story } = defineMeta({
		title: 'Library/Games',
		parameters: { layout: 'fullscreen' }
	});

	/** The rows after the header, once their games have been read. */
	async function loadedRows(canvasElement: HTMLElement): Promise<HTMLElement[]> {
		const table = await within(canvasElement).findByRole('table', { name: 'Games' });
		await waitFor(() => {
			void expect(within(table).queryByText('Loading')).toBeNull();
			void expect(within(table).getAllByRole('row').length).toBeGreaterThan(1);
		});
		return within(table).getAllByRole('row').slice(1);
	}
</script>

{#snippet app({ width, height, read, importState = { kind: 'idle' } }: Args)}
	<div style:width="{width}px" style:height="{height}px" class="bg-background">
		<GamesScreen list={new GameList(read)} {importState} {onimport} {onanalyse} {onexclude} {ondelete} />
	</div>
{/snippet}

<!-- Verifies: FR-DB-01 -->
<Story
	name="Large library"
	args={{ ...windows.small, read: library(50_000) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const rows = await loadedRows(canvasElement);
		await expect(rows[0]).toHaveTextContent(/20 Dec 2026.*Blitz.*3\+2.*You.*Marek Dvorak.*1–0.*Won/);
		// Only what is in view is in the page.
		await expect(rows.length).toBeLessThan(60);
		await expect(canvasElement.querySelector('[role="table"]')).toHaveAttribute('aria-rowcount', '50001');

		const viewport = within(canvasElement).getByRole('region', { name: 'Games list' });
		viewport.scrollTop = viewport.scrollHeight;
		await waitFor(async () =>
			expect((await loadedRows(canvasElement)).at(-1)).toHaveAttribute('aria-rowindex', '50001')
		);

		// Another order starts at the top.
		const header = within(canvasElement).getByRole('columnheader', { name: 'White' });
		await userEvent.click(within(header).getByRole('button'));
		await waitFor(() => expect(header).toHaveAttribute('aria-sort', 'ascending'));
		await waitFor(() => expect(viewport.scrollTop).toBe(0));
		await loadedRows(canvasElement);
	}}
/>

<!-- The signs, the shapes and the words say what the colours say (FR-ACC-05). -->
<!-- Verifies: FR-ACC-05 -->
<Story
	name="Results and time controls"
	args={{ ...windows.small, read: async () => ({ total: endings.length, games: endings }) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		const rows = await loadedRows(canvasElement);
		const badge = (row: number) => within(rows[row]!).queryByTitle(/^(Won|Lost|Drawn)$/);
		await expect(badge(0)).toHaveTextContent('Won');
		await expect(badge(1)).toHaveTextContent('Lost');
		await expect(badge(2)).toHaveTextContent('Drawn');
		const icons = [0, 1, 2].map((row) => badge(row)?.querySelector('svg')?.innerHTML);
		await expect(new Set(icons).size).toBe(3);
		// No result yet, and a game of other people.
		await expect(badge(3)).toBeNull();
		await expect(rows[3]).toHaveTextContent('No result');
		await expect(badge(4)).toBeNull();
		await expect(within(rows[4]!).getByText('Marek Dvorak')).toHaveClass('font-semibold');

		// The kind of time control is in words only where there is no time to show.
		await expect(within(rows[1]!).getByText('Blitz')).toHaveClass('sr-only');
		await expect(within(rows[3]!).getByText('Classical')).not.toHaveClass('sr-only');
	}}
/>

<!-- Verifies: FR-IMP-10, FR-DB-06 -->
<Story
	name="Actions for a game"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		for (const action of [onanalyse, onexclude, ondelete]) action.mockClear();
		const rows = await loadedRows(canvasElement);
		// The player's own name is "You", with the name itself on hover.
		await expect(within(rows[0]!).getByText('You')).toHaveAttribute('title', 'Anna Lindqvist');
		await expect(rows[2]).toHaveTextContent('Left out of statistics');

		const choose = async (row: number, name: string) => {
			const button = within(rows[row]!).getByRole('button', { name: /^Actions for/ });
			button.focus();
			await userEvent.keyboard('{Enter}');
			await userEvent.click(await screen.findByRole('menuitem', { name }));
			await waitFor(() => expect(button).toHaveFocus());
			await animationsSettled(document.body);
		};
		await choose(1, 'Open in Analyze');
		await expect(onanalyse).toHaveBeenCalledWith(game(1));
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
		await loadedRows(canvasElement);
		const viewport = within(canvasElement).getByRole('region', { name: 'Games list' });
		await expect(viewport.scrollWidth).toBe(viewport.clientWidth);
		await expect(within(canvasElement).queryByRole('columnheader', { name: 'Source' })).toBeNull();
		// The time control stands under the date, so its header has no room for a button.
		const time = within(canvasElement).getByRole('columnheader', { name: 'Time' });
		await expect(within(time).queryByRole('button')).toBeNull();
	}}
/>

<!-- Verifies: FR-DB-01 -->
<Story
	name="Filter by time control"
	args={{ ...windows.small, read: library(300) } as Args}
	template={app}
	play={async ({ canvasElement }) => {
		await loadedRows(canvasElement);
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
		await loadedRows(canvasElement);
		const player = within(canvasElement).getByRole('searchbox', { name: 'Player' });
		await userEvent.type(player, 'nobody');
		await userEvent.click(await within(canvasElement).findByRole('button', { name: 'Clear filters' }));
		await loadedRows(canvasElement);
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
		await loadedRows(canvasElement);
		await expect(within(canvasElement).getByRole('button', { name: 'Importing, 62%' })).toBeVisible();
	}}
/>
