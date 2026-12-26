<!-- The jobs panel (FR-APP-07), and the cards on the Settings screen for background work and the network. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import BackgroundCard from '#lib/jobs/BackgroundCard.svelte';
	import type { Job } from '#lib/jobs/format.ts';
	import JobsSheet from '#lib/jobs/JobsSheet.svelte';
	import NetworkCard from '#lib/network/NetworkCard.svelte';
	import { animationsSettled } from './helpers.ts';

	const NOW = Date.UTC(2026, 11, 22, 12);

	const onchange = fn();
	const ondetails = fn();
	const onclose = fn();

	const totals = { read: 6400, stored: 6390, continued: 0, alreadyPresent: 7, variants: 2, broken: 1 };
	const importOf = (names: string[]): Job['work'] => ({
		kind: 'import',
		offer: { names, fileCount: names.length, games: 12400, regulars: [], unreadable: [] },
		totals
	});
	const syncOf = (account: number, changes: { waitingUntil?: number } = {}): Job['work'] => ({
		kind: 'sync',
		account,
		site: account === 1 ? 'chesscom' : 'lichess',
		report: { totals, filtered: 0, done: 11, of: 60, waitingUntil: null, ...changes }
	});

	const jobs: Job[] = [
		{
			id: 1,
			work: importOf(['club-championship-2026.pgn', 'b.pgn', 'c.pgn']),
			state: { kind: 'running' },
			progress: { done: 6400, of: 12400 },
			secondsLeft: 130
		},
		{ id: 2, work: importOf([]), state: { kind: 'queued' }, progress: null, secondsLeft: null },
		{
			id: 3,
			work: syncOf(1, { waitingUntil: NOW + 42_000 }),
			state: { kind: 'running' },
			progress: { done: 11, of: 60 },
			secondsLeft: null
		},
		{
			id: 4,
			work: syncOf(2),
			state: { kind: 'paused' },
			progress: { done: 11, of: 60 },
			secondsLeft: null
		},
		{
			id: 8,
			work: { kind: 'review', done: 3, of: 20, now: null },
			state: { kind: 'running' },
			progress: { done: 212, of: 1300 },
			secondsLeft: 95
		},
		{
			id: 10,
			work: { kind: 'download', pack: 'starter', waitingUntil: null },
			state: { kind: 'running' },
			progress: { done: 11_000_000, of: 22_000_000 },
			secondsLeft: 20
		}
	];
	const ended: Job[] = [
		{
			id: 5,
			work: importOf(['club.pgn']),
			state: { kind: 'failed', reason: 'The disk is full. Free some space, then try again.' },
			progress: null,
			secondsLeft: null
		},
		{
			id: 9,
			work: { kind: 'review', done: 20, of: 20, now: null },
			state: { kind: 'done' },
			progress: { done: 1300, of: 1300 },
			secondsLeft: null
		},
		{ id: 6, work: syncOf(1), state: { kind: 'done' }, progress: null, secondsLeft: null },
		{ id: 7, work: importOf(['old.pgn']), state: { kind: 'cancelled' }, progress: null, secondsLeft: null }
	];

	const { Story } = defineMeta({ title: 'Settings/Jobs and network' });

	type SheetArgs = Pick<ComponentProps<typeof JobsSheet>, 'jobs' | 'error'>;

	async function openPanel() {
		const panel = await screen.findByRole('dialog', { name: 'Jobs' });
		await animationsSettled(document.body);
		return within(panel);
	}
</script>

{#snippet sheet(args: SheetArgs)}
	<JobsSheet
		open
		now={NOW}
		accounts={new Map([
			[1, 'Anna_L77'],
			[2, 'anna_l77']
		])}
		{onchange}
		{ondetails}
		{onclose}
		{...args}
	/>
{/snippet}

<!-- Verifies: FR-APP-07 -->
<Story
	name="Jobs under way"
	args={{ jobs } as SheetArgs}
	template={sheet}
	play={async () => {
		onchange.mockClear();
		const view = await openPanel();
		await expect(view.getByText('6,400 of 12,400 games, about 2 minutes left')).toBeVisible();
		await expect(view.getByText('Waiting 42 s for Chess.com')).toBeVisible();
		await expect(view.getByText('Paused at 18%')).toBeVisible();
		await expect(
			view.getByRole('progressbar', { name: 'Progress of club-championship-2026.pgn and 2 more' })
		).toHaveValue(6400);
		await expect(view.getByText('Reviewed 3 of 20 games, about 2 minutes left')).toBeVisible();
		await expect(view.getByText('11 MB of 22 MB, less than a minute left')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Pause Pasted games, Import' }));
		await expect(onchange).toHaveBeenLastCalledWith(jobs[1], 'pause');
		await userEvent.click(view.getByRole('button', { name: 'Resume anna_l77, Lichess' }));
		await expect(onchange).toHaveBeenLastCalledWith(jobs[3], 'resume');
		await userEvent.click(view.getByRole('button', { name: 'Cancel Anna_L77, Chess.com' }));
		await expect(onchange).toHaveBeenLastCalledWith(jobs[2], 'cancel');
	}}
/>

<!-- Verifies: FR-APP-07 -->
<Story
	name="Jobs that have ended"
	args={{ jobs: ended } as SheetArgs}
	template={sheet}
	play={async () => {
		const view = await openPanel();
		await expect(view.getByText('The disk is full. Free some space, then try again.')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Retry club.pgn, Import' }));
		await expect(onchange).toHaveBeenLastCalledWith(ended[0], 'resume');
		await expect(view.getByText('20 games reviewed')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Details of Anna_L77, Chess.com' }));
		await expect(ondetails).toHaveBeenLastCalledWith(ended[2]);
		await userEvent.click(view.getByRole('button', { name: 'Remove old.pgn, Import' }));
		await expect(onchange).toHaveBeenLastCalledWith(ended[3], 'remove');
		// The button goes, so the focus moves to a place that stays.
		await expect(view.getByRole('heading', { name: 'Jobs' })).toHaveFocus();
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story
	name="No jobs"
	args={{ jobs: [], error: 'The library is busy. Try again.' } as SheetArgs}
	template={sheet}
	play={async () => {
		const view = await openPanel();
		await expect(view.getByText(/^Nothing is running/)).toBeVisible();
		await expect(view.getByRole('alert')).toHaveTextContent('The library is busy');
	}}
/>

{#snippet background(args: ComponentProps<typeof BackgroundCard>)}
	<div class="max-w-xl"><BackgroundCard {...args} /></div>
{/snippet}

<!-- Verifies: FR-APP-08, FR-REV-01 -->
<Story
	name="Background work"
	args={{
		activity: null,
		notifications: true,
		automaticReviews: 20,
		onjobs: fn(),
		onautomaticreviews: fn(),
		onnotifications: fn()
	}}
	template={background}
	play={async ({ canvasElement, args }) => {
		const view = within(canvasElement);
		await expect(view.getByText('Nothing is running.')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Show jobs' }));
		await expect(args.onjobs).toHaveBeenCalled();
		await userEvent.click(view.getByRole('switch', { name: 'Notifications' }));
		await expect(args.onnotifications).toHaveBeenLastCalledWith(false);
		const reviews = view.getByRole('button', { name: /^Review new games/ });
		await expect(reviews).toHaveTextContent('The 20 newest games');
		await userEvent.click(reviews);
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'Off' }));
		await expect(args.onautomaticreviews).toHaveBeenLastCalledWith(0);
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await animationsSettled(document.body);
	}}
/>

<Story
	name="Background work that failed"
	args={{
		activity: 'failed',
		notifications: false,
		automaticReviews: 0,
		onjobs: fn(),
		onautomaticreviews: fn(),
		onnotifications: fn()
	}}
	template={background}
/>

<!-- Verifies: FR-DAT-08 -->
<Story
	name="Network"
	args={{
		offline: false,
		hosts: [
			{ host: 'api.chess.com', name: 'Chess.com', purpose: 'Fetches the games of the accounts you add.' },
			{ host: 'lichess.org', name: 'Lichess', purpose: 'Fetches the games of the accounts you add.' },
			{
				host: 'github.com',
				name: 'GitHub',
				purpose: 'Says which puzzle packs there are, and where to download them.'
			},
			{
				host: 'release-assets.githubusercontent.com',
				name: 'GitHub',
				purpose: 'Sends the puzzle packs that you download.'
			}
		],
		onoffline: fn()
	} as ComponentProps<typeof NetworkCard>}
	play={async ({ canvasElement, args }) => {
		const view = within(canvasElement);
		await expect(view.getByText('api.chess.com')).toBeVisible();
		await expect(view.getByText('lichess.org')).toBeVisible();
		await expect(view.getByText('github.com')).toBeVisible();
		view.getByRole('switch', { name: 'Stay offline' }).focus();
		await userEvent.keyboard(' ');
		await expect(args.onoffline).toHaveBeenLastCalledWith(true);
	}}
>
	{#snippet template(args)}
		<div class="max-w-xl"><NetworkCard {...args} /></div>
	{/snippet}
</Story>
