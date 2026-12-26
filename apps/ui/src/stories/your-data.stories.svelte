<!-- Taking the data out of Chesson, and deleting it, on the Settings screen (FR-DAT-05, FR-DAT-06). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, within } from 'storybook/test';
	import EraseCard from '#lib/your-data/EraseCard.svelte';
	import EraseDialog from '#lib/your-data/EraseDialog.svelte';
	import ExportCard from '#lib/your-data/ExportCard.svelte';
	import { animationsSettled } from './helpers.ts';

	const onexport = fn();
	const onask = fn();
	const onerase = fn();
	const onclose = fn();

	const { Story } = defineMeta({
		title: 'Settings/Export and delete',
		component: ExportCard,
		args: { onexport },
		beforeEach: () => {
			for (const event of [onexport, onask, onerase, onclose]) event.mockClear();
		}
	});

	const openDialog = async () => {
		const dialog = within(await screen.findByRole('dialog', { name: 'Delete all data?' }));
		await animationsSettled(document.body);
		return dialog;
	};
</script>

<!-- Verifies: FR-DAT-05 -->
<Story
	name="Export"
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		for (const [name, what] of [
			['Games', 'games'],
			['Game statistics', 'gameStatistics'],
			['Puzzle statistics', 'puzzleStatistics'],
			['Everything', 'everything']
		]) {
			await userEvent.click(card.getByRole('button', { name: `Save: ${name}` }));
			await expect(onexport).toHaveBeenLastCalledWith(what);
		}
	}}
/>

<Story
	name="Exporting"
	args={{ exporting: 'games' }}
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		for (const button of card.getAllByRole('button')) await expect(button).toBeDisabled();
		await expect(card.getByText('Saving…')).toBeVisible();
	}}
/>

<Story name="Not exported" args={{ error: 'The disk is full. Free some space and try again.' }} />

<Story
	name="Delete all data"
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Delete all data…' }));
		await expect(onask).toHaveBeenCalledOnce();
	}}
>
	{#snippet template()}<EraseCard {onask} />{/snippet}
</Story>

<!-- Verifies: FR-APP-14, FR-DAT-06 -->
<Story
	name="Asking first"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByText(/your games, their reviews, .* can't be undone/)).toBeVisible();
		const erase = dialog.getByRole('button', { name: 'Delete all data' });
		await expect(erase).toBeDisabled();
		const word = dialog.getByRole('textbox', { name: 'Type “delete” to confirm' });
		await userEvent.type(word, 'delet{Enter}');
		await expect(erase).toBeDisabled();
		await expect(onerase).not.toHaveBeenCalled();
		await userEvent.clear(word);
		await userEvent.type(word, ' Delete{Enter}');
		await expect(onerase).toHaveBeenLastCalledWith(true);
		await userEvent.click(dialog.getByRole('checkbox', { name: 'Also delete the backups on this computer' }));
		await expect(dialog.getByText(/nobody can bring your data back/)).toBeVisible();
		await userEvent.click(erase);
		await expect(onerase).toHaveBeenLastCalledWith(false);
		await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }));
		await expect(onclose).toHaveBeenCalled();
	}}
>
	{#snippet template()}<EraseDialog open {onerase} {onclose} />{/snippet}
</Story>

<Story
	name="Deleting"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByRole('button', { name: 'Deleting…' })).toBeDisabled();
	}}
>
	{#snippet template()}<EraseDialog open isErasing {onerase} {onclose} />{/snippet}
</Story>

<!-- Verifies: FR-DAT-06 -->
<Story
	name="Token stays"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByRole('alert')).toHaveTextContent(/nothing is deleted yet/);
		await userEvent.type(dialog.getByRole('textbox'), 'delete');
		await userEvent.click(dialog.getByRole('button', { name: 'Delete everything else' }));
		await expect(onerase).toHaveBeenCalledWith(true);
	}}
>
	{#snippet template()}
		<EraseDialog open tokenStays="The system's keychain can't be used: it is locked." {onerase} {onclose} />
	{/snippet}
</Story>

<Story name="Not deleted" play={async () => void (await openDialog())}>
	{#snippet template()}
		<EraseDialog open error="The disk is full. Free some space and try again." {onerase} {onclose} />
	{/snippet}
</Story>
