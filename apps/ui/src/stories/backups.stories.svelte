<!-- The backups on the Settings screen, and restoring one (FR-DAT-03, FR-DAT-04). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, within } from 'storybook/test';
	import BackupsCard from '#lib/backup/BackupsCard.svelte';
	import RestoreDialog from '#lib/backup/RestoreDialog.svelte';
	import { BEFORE_ERASE, BEFORE_RESTORE, daily, OFFERED } from './backups.ts';
	import { animationsSettled } from './helpers.ts';

	const onsave = fn();
	const onchoose = fn();
	const onlook = fn();
	const onrestore = fn();
	const onclose = fn();

	const { Story } = defineMeta({
		title: 'Settings/Backups',
		component: BackupsCard,
		args: { made: { backups: [daily(0, 1156), daily(1, 1150)], trouble: null }, onsave, onchoose, onlook },
		beforeEach: () => {
			for (const event of [onsave, onchoose, onlook, onrestore, onclose]) event.mockClear();
		}
	});

	const openDialog = async () => {
		const dialog = within(await screen.findByRole('dialog', { name: 'Restore this backup?' }));
		await animationsSettled(document.body);
		return dialog;
	};
</script>

<!-- Verifies: FR-DAT-03, UF-16 -->
<Story
	name="Daily backups"
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		const rows = within(card.getByRole('list', { name: 'Backups on this computer' })).getAllByRole(
			'listitem'
		);
		await expect(rows).toHaveLength(2);
		await expect(rows[0]).toHaveTextContent('26 Dec 2026, 09:30');
		await expect(rows[0]).toHaveTextContent('Daily backup, 1,156 games');
		await userEvent.click(card.getByRole('button', { name: 'Restore the backup of 26 Dec 2026, 09:30' }));
		await expect(onlook).toHaveBeenCalledWith(daily(0, 1156));
		await userEvent.click(card.getByRole('button', { name: 'Back up now' }));
		await expect(onsave).toHaveBeenCalledOnce();
		await userEvent.click(card.getByRole('button', { name: 'Restore from a file…' }));
		await expect(onchoose).toHaveBeenCalledOnce();
	}}
/>

<Story name="Before the first one" args={{ made: { backups: [], trouble: null } }} />

<Story
	name="After restoring and deleting"
	args={{ made: { backups: [BEFORE_RESTORE, daily(0, 1156), BEFORE_ERASE], trouble: null } }}
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		await expect(card.getByText('From before you restored a backup, 1 game')).toBeVisible();
		await expect(card.getByText('From before you deleted all data, 902 games')).toBeVisible();
	}}
/>

<Story
	name="Not made"
	args={{
		made: {
			backups: [daily(3, 1140)],
			trouble: 'There is not enough free space for the daily backup. Free some space.'
		}
	}}
/>

<Story
	name="Saving"
	args={{ isSaving: true }}
	play={async ({ canvasElement }) => {
		// Restoring one would end the app before the file is complete.
		const buttons = within(canvasElement).getAllByRole('button');
		for (const button of buttons) await expect(button).toBeDisabled();
	}}
/>

<Story
	name="Refused"
	args={{ error: 'This backup was made by a newer version of Chesson. Update Chesson first.' }}
/>

<!-- Verifies: FR-DAT-04, FR-APP-14 -->
<Story
	name="Preview"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByText('26 Dec 2026, 09:30')).toBeVisible();
		await expect(dialog.getByText('1,156')).toBeVisible();
		await expect(dialog.getByText('0.1.0')).toBeVisible();
		// It names what is replaced.
		await expect(
			dialog.getByText(/your 1,204 games, their reviews, your training and your settings/)
		).toBeVisible();
		await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }));
		await expect(onclose).toHaveBeenCalled();
		await expect(onrestore).not.toHaveBeenCalled();
		await userEvent.click(dialog.getByRole('button', { name: 'Restore and restart' }));
		await expect(onrestore).toHaveBeenCalledOnce();
	}}
>
	{#snippet template()}<RestoreDialog backup={OFFERED} {onrestore} {onclose} />{/snippet}
</Story>

<Story name="Restoring" play={async () => void (await openDialog())}>
	{#snippet template()}<RestoreDialog backup={OFFERED} isRestoring {onrestore} {onclose} />{/snippet}
</Story>

<Story name="Not restored" play={async () => void (await openDialog())}>
	{#snippet template()}
		<RestoreDialog
			backup={{ ...OFFERED, contents: { ...OFFERED.contents, appVersion: null }, gamesNow: null }}
			error="The disk is full. Free some space and try again."
			{onrestore}
			{onclose}
		/>
	{/snippet}
</Story>

<!-- Verifies: FR-DAT-04, FR-DAT-09 -->
<Story
	name="Instead of a moved library"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByText(/the file in \/Volumes\/Chess stays there/)).toBeVisible();
	}}
>
	{#snippet template()}
		<RestoreDialog backup={{ ...OFFERED, gamesNow: null }} movedTo="/Volumes/Chess" {onrestore} {onclose} />
	{/snippet}
</Story>
