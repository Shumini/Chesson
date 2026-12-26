<!-- The import window (UF-02) in each of its states. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, within } from 'storybook/test';
	import type {
		ImportStateDto_Serialize as ImportState,
		OfferDto as Offer,
		ReportDto_Serialize as Report
	} from '#lib/bindings.ts';
	import ImportDialog from '#lib/library/ImportDialog.svelte';
	import { animationsSettled } from './helpers.ts';

	interface Args {
		state: ImportState;
		error?: string;
	}

	const actions = {
		onaccount: fn(),
		onchoose: fn(),
		onpaste: fn(),
		onmark: fn(),
		onstart: fn(),
		oncancel: fn(),
		onclose: fn(),
		ongames: fn(),
		onreviewall: fn()
	};

	const offer: Offer = {
		names: ['club-2025.pgn', 'league.pgn'],
		fileCount: 2,
		games: 12_000,
		regulars: [
			{ name: 'Lindqvist, Anna', games: 7400 },
			{ name: 'anna_l77', games: 4600 }
		],
		unreadable: []
	};
	const totals = { read: 4500, stored: 4440, continued: 0, alreadyPresent: 45, variants: 3, broken: 12 };
	const report: Report = {
		end: { kind: 'finished' },
		totals: { read: 12_000, stored: 11_940, continued: 0, alreadyPresent: 45, variants: 3, broken: 12 },
		broken: Array.from({ length: 12 }, (_, i) => ({
			file: 'league.pgn',
			number: i * 7 + 3,
			line: i * 140 + 31,
			reason: 'Illegal move Rxe8 in position rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2'
		})),
		unreadable: []
	};
	const done = (changes: Partial<Report>): ImportState => ({
		kind: 'done',
		offer,
		report: { ...report, ...changes }
	});

	const { Story } = defineMeta({ title: 'Library/Import window' });

	async function openDialog(name: string) {
		for (const action of Object.values(actions)) action.mockClear();
		const dialog = await screen.findByRole('dialog', { name });
		await animationsSettled(document.body);
		return within(dialog);
	}
</script>

{#snippet dialog({ state, error }: Args)}
	<ImportDialog open {state} {error} mine={['anna_l77']} {...actions} />
{/snippet}

<!-- Verifies: FR-IMP-06 -->
<Story
	name="Choose"
	args={{ state: { kind: 'idle' } } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import games');
		await userEvent.click(view.getByRole('button', { name: 'Chess.com or Lichess' }));
		await expect(actions.onaccount).toHaveBeenCalledOnce();
		await userEvent.click(view.getByRole('button', { name: 'Choose files' }));
		await userEvent.click(view.getByRole('button', { name: 'Choose a folder' }));
		await expect(actions.onchoose.mock.calls).toEqual([[false], [true]]);
		const use = view.getByRole('button', { name: 'Use this text' });
		await expect(use).toBeDisabled();
		await userEvent.type(view.getByRole('textbox', { name: 'Or paste games' }), '1. e4 e5 *');
		await userEvent.click(use);
		await expect(actions.onpaste).toHaveBeenCalledWith('1. e4 e5 *');
	}}
/>

<Story
	name="Refused"
	args={{
		state: { kind: 'idle' },
		error: 'An import is already running. Wait for it to finish, or cancel it first.'
	} as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import games');
		await expect(view.getByRole('alert')).toHaveTextContent('An import is already running.');
	}}
/>

<Story
	name="Counting"
	args={{ state: { kind: 'counting' } } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import games');
		await userEvent.click(view.getByRole('button', { name: 'Cancel' }));
		await expect(actions.oncancel).toHaveBeenCalledOnce();
	}}
/>

<!-- Verifies: FR-IMP-06, FR-IMP-10 -->
<Story
	name="Counted"
	args={{ state: { kind: 'ready', offer } } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import games');
		await expect(view.getByRole('status')).toHaveTextContent('12,000 games');
		await expect(actions.onstart).not.toHaveBeenCalled();
		const start = view.getByRole('button', { name: 'Import 12,000 games' });
		await expect(start).toHaveFocus();
		const you = within(view.getByRole('group', { name: 'Which of these is you?' }));
		await expect(you.getByRole('checkbox', { name: /anna_l77/ })).toBeChecked();
		await userEvent.click(you.getByRole('checkbox', { name: /Lindqvist, Anna/ }));
		await expect(actions.onmark).toHaveBeenCalledWith('Lindqvist, Anna', true);
		start.focus();
		await userEvent.keyboard('{Enter}');
		await expect(actions.onstart).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Nothing found"
	args={{
		state: {
			kind: 'ready',
			offer: {
				names: [],
				fileCount: 0,
				games: 0,
				regulars: [],
				unreadable: [{ path: '/games/old/locked.pgn', reason: 'Permission denied' }]
			}
		}
	} as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import games');
		await expect(view.getByRole('status')).toHaveTextContent('No games found');
		await expect(view.getByText('/games/old/locked.pgn')).toBeVisible();
		await expect(view.queryByRole('button', { name: /^Import/ })).toBeNull();
	}}
/>

<Story
	name="Importing"
	args={{ state: { kind: 'importing', offer, totals } } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Importing games');
		await expect(view.getByRole('progressbar')).toHaveAttribute('value', '4500');
		await userEvent.click(view.getByRole('button', { name: 'Continue in the background' }));
		await expect(actions.onclose).toHaveBeenCalledOnce();
		await expect(actions.oncancel).not.toHaveBeenCalled();
	}}
/>

<!-- Verifies: FR-IMP-07 -->
<Story
	name="Finished with problems"
	args={{ state: done({}) } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import finished');
		await expect(
			view.getByText('11,940 games imported, 45 already in your library, 15 skipped.')
		).toBeVisible();
		await expect(view.getByText('3 games of a chess variant were skipped.', { exact: false })).toBeVisible();
		await expect(view.getByText('league.pgn, game 3, line 31')).toBeVisible();
		const dialog = screen.getByRole('dialog');
		await expect(dialog.scrollWidth).toBe(dialog.clientWidth);
		await expect(view.getByRole('button', { name: 'Copy report' })).toBeVisible();
	}}
/>

<Story
	name="Finished"
	args={{ state: done({ totals: { ...totals, variants: 0, broken: 0 }, broken: [] }) } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import finished');
		await expect(view.queryByRole('button', { name: 'Copy report' })).toBeNull();
		await userEvent.click(view.getByRole('button', { name: 'See your games' }));
		await expect(actions.ongames).toHaveBeenCalledOnce();
	}}
/>

<!-- Only the newest games are reviewed by themselves, so that the app asks about the others. -->
<!-- Verifies: FR-REV-11, UF-11 -->
<Story
	name="Finished with many games"
	args={{ state: done({ totals: { ...totals, variants: 0, broken: 0 }, broken: [] }) } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import finished');
		await expect(view.getByRole('button', { name: 'See your games' })).toHaveFocus();
		await userEvent.click(view.getByRole('button', { name: 'Analyze all games…' }));
		await expect(actions.onreviewall).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Finished with few games"
	args={{ state: done({ totals: { ...totals, stored: 20, variants: 0, broken: 0 }, broken: [] }) } as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import finished');
		await expect(view.queryByRole('button', { name: 'Analyze all games…' })).toBeNull();
	}}
/>

<Story
	name="Disk full"
	args={{
		state: done({ end: { kind: 'failed', reason: 'The disk is full. Free some space and try again.' } })
	} as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import stopped');
		await expect(view.getByRole('alert')).toHaveTextContent('The disk is full.');
	}}
/>

<!-- The library had every game already, so there is nothing new to look at. -->
<Story
	name="Finished with nothing new"
	args={{
		state: done({ totals: { ...totals, stored: 0, variants: 0, broken: 0 }, broken: [] })
	} as Args}
	template={dialog}
	play={async () => {
		const view = await openDialog('Import finished');
		await userEvent.click(view.getByRole('button', { name: 'Done' }));
		await expect(actions.onclose).toHaveBeenCalledOnce();
	}}
/>
