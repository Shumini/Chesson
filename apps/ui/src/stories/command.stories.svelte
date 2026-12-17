<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import CommandPaletteDemo from './CommandPaletteDemo.svelte';
	import { animationsSettled } from './helpers.ts';

	const { Story } = defineMeta({
		title: 'Components/Command palette',
		component: CommandPaletteDemo,
		argTypes: { mode: { control: 'inline-radio', options: ['inline', 'dialog'] } },
		args: { mode: 'inline', onSelect: fn() }
	});
</script>

<Story
	name="Inline"
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.type(canvas.getByRole('combobox'), 'flip');
		await waitFor(() => expect(canvas.getAllByRole('option')).toHaveLength(1));
		await userEvent.keyboard('{Enter}');
		await expect(args.onSelect).toHaveBeenCalledWith('flip-board');
	}}
/>

<Story
	name="No results"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.type(canvas.getByRole('combobox'), 'castle queenside');
		await expect(await canvas.findByText('No matching commands.')).toBeVisible();
	}}
/>

<Story
	name="Disabled command"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('option', { name: 'Engine settings' })).toHaveAttribute(
			'aria-disabled',
			'true'
		);
	}}
/>

<!-- Opened with Ctrl+K and left open so that the accessibility check scans the dialog. -->
<Story
	name="Dialog"
	args={{ mode: 'dialog' }}
	play={async ({ args }) => {
		await userEvent.keyboard('{Control>}k{/Control}');
		const dialog = await screen.findByRole('dialog');
		await animationsSettled(document.body);
		await expect(within(dialog).getByRole('combobox')).toHaveFocus();
		await userEvent.keyboard('{ArrowDown}{Enter}');
		await expect(args.onSelect).toHaveBeenCalledWith('open-pgn');
	}}
/>
