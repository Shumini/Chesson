<!-- Where the player's data is, on the Settings screen. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import DataCard from '#lib/library/DataCard.svelte';

	const file = {
		path: '/Users/anna/Library/Application Support/app.chesson.desktop/library.sqlite',
		bytes: 48_300_000
	};
	const onopen = fn();

	const { Story } = defineMeta({
		title: 'Settings/Your data',
		component: DataCard,
		args: { file, onopen }
	});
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
	}}
/>

<Story
	name="Folder not opened"
	args={{ error: 'The folder could not be opened: No such file or directory' }}
/>

<Story name="Not read" args={{ file: null, error: 'The library could not be read: Permission denied' }} />
