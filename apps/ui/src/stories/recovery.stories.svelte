<!-- What the player sees when their library can't be used (NFR-REL-08, UF-16). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { APP_NAME } from '#lib/app-name.ts';
	import RecoveryScreen from '#lib/backup/RecoveryScreen.svelte';
	import { daily } from './backups.ts';
	import { animationsSettled } from './helpers.ts';

	const onlook = fn();
	const onchoose = fn();
	const onretry = fn();
	const onrescue = fn();
	const onempty = fn();
	const onreport = fn();
	const events = { onlook, onchoose, onretry, onrescue, onempty, onreport };
	const latest = daily(0, 1156);

	const { Story } = defineMeta({
		title: 'Recovery/Screen',
		component: RecoveryScreen,
		args: {
			problem: { kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest },
			...events
		},
		globals: { viewport: { value: 'desktop' } },
		parameters: { layout: 'fullscreen' },
		beforeEach: () => {
			for (const event of Object.values(events)) event.mockClear();
		}
	});

	const press = async (name: string) => userEvent.click(await screen.findByRole('button', { name }));
	/** The main thing to do. There is one at most (NFR-USE-05). */
	const mainButtons = () =>
		Array.from(document.querySelectorAll('[data-slot=button]'))
			.filter((button) => button.className.includes('bg-primary '))
			.map((button) => button.textContent.trim());
</script>

{#snippet template(args: ComponentProps<typeof RecoveryScreen>)}
	<div class="h-screen"><RecoveryScreen {...args} /></div>
{/snippet}

<!-- Verifies: NFR-REL-08, UF-16 -->
<Story
	name="Damaged"
	{template}
	play={async () => {
		await expect(screen.getByRole('heading', { level: 1, name: 'Your library is damaged' })).toHaveFocus();
		await expect(screen.getByText('26 Dec 2026, 09:30, 1,156 games')).toBeVisible();
		await expect(mainButtons()).toEqual(['Restore the latest backup']);
		await press('Restore the latest backup');
		await expect(onlook).toHaveBeenCalledWith(latest);
		await press('Choose another backup…');
		await expect(onchoose).toHaveBeenCalledOnce();
	}}
/>

<!-- Verifies: UF-16, FR-APP-14 -->
<Story
	name="Without a backup"
	{template}
	args={{ problem: { kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest: null } }}
	play={async () => {
		await expect(screen.getByText(/There is no backup on this computer/)).toBeVisible();
		await press('Save the games that can be read…');
		await expect(onrescue).toHaveBeenCalledOnce();
		await press('Start with an empty library…');
		const dialog = within(await screen.findByRole('dialog', { name: 'Start with an empty library?' }));
		await animationsSettled(document.body);
		await expect(dialog.getByText(/without your games, their reviews, your training/)).toBeVisible();
		await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }));
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await expect(onempty).not.toHaveBeenCalled();
		await press('Start with an empty library…');
		await press('Start empty');
		await expect(onempty).toHaveBeenCalledOnce();
		await animationsSettled(document.body);
	}}
/>

<Story
	name="Saving the games"
	{template}
	args={{ isRescuing: true }}
	play={async () => {
		// Each of the others would end the app before the file is complete.
		for (const button of screen.getAllByRole('button')) await expect(button).toBeDisabled();
	}}
/>

<Story
	name="Games saved"
	{template}
	args={{
		problem: { kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest: null },
		rescued: 1150
	}}
	play={async () => {
		await expect(screen.getByRole('status')).toHaveTextContent('1,150 games saved.');
	}}
/>

<Story
	name="Nothing to save"
	{template}
	args={{
		problem: { kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest: null },
		error: 'The library is damaged'
	}}
/>

<!-- Verifies: NFR-REL-08 -->
<Story
	name="Missing"
	{template}
	args={{ problem: { kind: 'missing', reason: 'The library is missing', movedTo: null, latest } }}
	play={async () => {
		await expect(mainButtons()).toEqual(['Try again']);
		await press('Try again');
		await expect(onretry).toHaveBeenCalledOnce();
		await expect(screen.queryByRole('button', { name: /Save the games/ })).toBeNull();
	}}
/>

<!-- Verifies: FR-DAT-09, NFR-REL-08 -->
<Story
	name="Moved and missing"
	{template}
	args={{
		problem: { kind: 'missing', reason: 'The library is missing', movedTo: '/Volumes/Chess', latest }
	}}
	play={async () => {
		await expect(
			screen.getByRole('heading', { level: 1, name: `${APP_NAME} can't find your library` })
		).toBeVisible();
		await expect(screen.getByText(/in \/Volumes\/Chess, but it is not there/)).toBeVisible();
		await expect(mainButtons()).toEqual(['Try again']);
		await press('Start with an empty library…');
		const about = await screen.findByText(/keeps the new library in its own folder/);
		await animationsSettled(document.body);
		await expect(about).toBeVisible();
	}}
/>

<Story
	name="From a newer version"
	{template}
	args={{
		problem: {
			kind: 'tooNew',
			reason: 'The library was made by a newer version of the app',
			movedTo: null,
			latest
		}
	}}
	play={async () => {
		await expect(screen.queryByRole('button', { name: /empty library/ })).toBeNull();
	}}
/>

<Story
	name="Not opened"
	{template}
	args={{ problem: { kind: 'other', reason: 'Unable to open database file.', movedTo: null, latest: null } }}
/>

<Story name="Phone" {template} globals={{ viewport: { value: 'phone' } }} />
