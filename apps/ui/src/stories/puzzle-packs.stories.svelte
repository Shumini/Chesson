<!-- The puzzle packs on the Settings screen (FR-DAT-01, FR-DAT-02). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import type { JobDto_Serialize as Job } from '#lib/bindings.ts';
	import PuzzlePacksCard from '#lib/puzzles/PuzzlePacksCard.svelte';
	import { FULL_OFFER, STARTER, STARTER_OFFER } from './puzzle-packs.ts';

	const ondownload = fn();
	const ondelete = fn();
	const onlook = fn();
	const onjob = fn();

	const download = (changes: Partial<Job>): Job => ({
		id: 1,
		work: { kind: 'download', pack: 'starter', waitingUntil: null },
		state: { kind: 'running' },
		progress: { done: 11_000_000, of: 22_000_000 },
		secondsLeft: 20,
		...changes
	});

	const { Story } = defineMeta({
		title: 'Settings/Puzzle packs',
		component: PuzzlePacksCard,
		args: {
			installed: [],
			offers: [STARTER_OFFER, FULL_OFFER],
			jobs: [],
			now: 0,
			ondownload,
			ondelete,
			onlook,
			onjob
		}
	});
</script>

<!-- Verifies: FR-DAT-01 -->
<Story
	name="Offered"
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('300,000 puzzles')).toBeVisible();
		await expect(view.getByText('22 MB to download, 85.3 MB on this computer')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Download: Starter pack' }));
		await expect(ondownload).toHaveBeenLastCalledWith('starter');
	}}
/>

<!-- Verifies: FR-DAT-01 -->
<Story
	name="On its way"
	args={{ jobs: [download({})] }}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('11 MB of 22 MB, less than a minute left')).toBeVisible();
		await expect(view.getByRole('progressbar', { name: 'Progress of Starter pack' })).toHaveValue(11_000_000);
		await userEvent.click(view.getByRole('button', { name: 'Cancel: Starter pack' }));
		await expect(onjob).toHaveBeenLastCalledWith(expect.objectContaining({ id: 1 }), 'cancel');
	}}
/>

<Story
	name="Failed"
	args={{
		jobs: [
			download({
				state: { kind: 'failed', reason: 'There is not enough room on the disk. Free 340 MB and try again.' },
				progress: null,
				secondsLeft: null
			})
		]
	}}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(
			view.getByText('There is not enough room on the disk. Free 340 MB and try again.')
		).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Retry: Starter pack' }));
		await expect(onjob).toHaveBeenLastCalledWith(expect.objectContaining({ id: 1 }), 'resume');
	}}
/>

<Story
	name="Paused while offline"
	args={{ offline: true, offers: null, jobs: [download({ state: { kind: 'paused' }, secondsLeft: null })] }}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('Paused at 50%')).toBeVisible();
		await expect(view.getByRole('button', { name: 'Resume: Starter pack' })).toBeVisible();
	}}
/>

<!-- Verifies: FR-DAT-02 -->
<Story
	name="Installed"
	args={{ installed: [STARTER] }}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('Version of 1 Dec 2026, 85.3 MB')).toBeVisible();
		await expect(view.queryByRole('button', { name: 'Update: Starter pack' })).toBeNull();
		await userEvent.click(view.getByRole('button', { name: 'Delete: Starter pack' }));
		await expect(ondelete).toHaveBeenLastCalledWith('starter');
	}}
/>

<!-- Verifies: FR-DAT-02 -->
<Story
	name="Newer version"
	args={{ installed: [STARTER], offers: [{ ...STARTER_OFFER, version: '2027-01-02' }] }}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('New version of 2 Jan 2027, 22 MB to download')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Update: Starter pack' }));
		await expect(ondownload).toHaveBeenLastCalledWith('starter');
	}}
/>

<Story name="Looking" args={{ installed: null, offers: null }} />

<Story name="Nothing offered" args={{ offers: [] }} />

<!-- Verifies: FR-APP-06 -->
<Story
	name="Offline"
	args={{ offers: null, offline: true }}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).getByText('Turn off Stay offline to download puzzles.')).toBeVisible();
	}}
/>

<Story
	name="GitHub not reached"
	args={{ offers: null, lookError: 'The puzzles can’t be downloaded right now: GitHub can’t be reached.' }}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByRole('alert')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Retry' }));
		await expect(onlook).toHaveBeenCalled();
	}}
/>
