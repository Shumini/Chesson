<!-- Where the player's data is, on the Settings screen, and moving it to another folder. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, within } from 'storybook/test';
	import PreparingScreen from '#lib/backup/PreparingScreen.svelte';
	import DataCard from '#lib/library/DataCard.svelte';
	import MoveDialog from '#lib/library/MoveDialog.svelte';
	import { animationsSettled } from './helpers.ts';

	const file = {
		path: '/Users/anna/Library/Application Support/app.chesson.desktop/library.sqlite',
		bytes: 48_300_000,
		isMoved: false,
		canMove: true
	};
	const onopen = fn();
	const onmove = fn();
	const onmoveback = fn();
	const onagree = fn();
	const onclose = fn();

	const { Story } = defineMeta({
		title: 'Settings/Your data',
		component: DataCard,
		args: { file, onopen, onmove, onmoveback },
		beforeEach: () => {
			for (const event of [onopen, onmove, onmoveback, onagree, onclose]) event.mockClear();
		}
	});

	const openDialog = async () => {
		const dialog = within(await screen.findByRole('dialog', { name: 'Move your library?' }));
		await animationsSettled(document.body);
		return dialog;
	};
</script>

<!-- Verifies: FR-DAT-09, FR-APP-09 -->
<Story
	name="File"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByText(file.path)).toBeVisible();
		await expect(canvas.getByText('48.3 MB')).toBeVisible();
		await userEvent.click(canvas.getByRole('button', { name: 'Open folder' }));
		await expect(onopen).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Move…' }));
		await expect(onmove).toHaveBeenCalledOnce();
		await expect(canvas.queryByRole('button', { name: 'Move back…' })).toBeNull();
	}}
/>

<!-- Verifies: FR-DAT-09 -->
<Story
	name="Moved"
	args={{ file: { ...file, path: '/Volumes/Chess/library.sqlite', isMoved: true } }}
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Move back…' }));
		await expect(onmoveback).toHaveBeenCalledOnce();
	}}
/>

<!-- Verifies: FR-DAT-09 -->
<Story
	name="On a phone"
	args={{ file: { ...file, canMove: false } }}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).queryByRole('button', { name: /Move/ })).toBeNull();
	}}
/>

<Story
	name="Folder not opened"
	args={{ error: 'The folder could not be opened: No such file or directory' }}
/>

<Story name="Not read" args={{ file: null, error: 'The library could not be read: Permission denied' }} />

<!-- Verifies: FR-DAT-09 -->
<Story
	name="Before moving"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByText('/Volumes/Chess')).toBeVisible();
		await expect(dialog.getByText(file.path)).toBeVisible();
		await expect(dialog.queryByText(/cloud service/)).toBeNull();
		await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }));
		await expect(onclose).toHaveBeenCalledOnce();
		await expect(onagree).not.toHaveBeenCalled();
		await userEvent.click(dialog.getByRole('button', { name: 'Move and restart' }));
		await expect(onagree).toHaveBeenCalledOnce();
	}}
>
	{#snippet template()}
		<MoveDialog
			folder={{ id: 1, path: '/Volumes/Chess', isSynced: false }}
			from={file.path}
			onmove={onagree}
			{onclose}
		/>
	{/snippet}
</Story>

<!-- Verifies: FR-DAT-09 -->
<Story
	name="To a synchronised folder"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByText(/can damage your library/)).toBeVisible();
		// The player decides.
		await expect(dialog.getByRole('button', { name: 'Move and restart' })).toBeEnabled();
	}}
>
	{#snippet template()}
		<MoveDialog
			folder={{ id: 1, path: '/Users/anna/Dropbox/Chess', isSynced: true }}
			from={file.path}
			onmove={onagree}
			{onclose}
		/>
	{/snippet}
</Story>

<Story
	name="Not prepared"
	play={async () => {
		const dialog = await openDialog();
		await expect(dialog.getByRole('alert')).toHaveTextContent('Choose another one.');
	}}
>
	{#snippet template()}
		<MoveDialog
			folder={{ id: 1, path: '/Volumes/Chess', isSynced: false }}
			from={file.path}
			error="There is a Chesson library in this folder already. Choose another one."
			onmove={onagree}
			{onclose}
		/>
	{/snippet}
</Story>

<!-- Verifies: FR-DAT-09 -->
<Story
	name="Getting ready"
	parameters={{ layout: 'fullscreen' }}
	play={async () => {
		await expect(screen.getByRole('status')).toHaveTextContent('Getting your library ready');
	}}
>
	{#snippet template()}
		<div class="h-screen"><PreparingScreen /></div>
	{/snippet}
</Story>
