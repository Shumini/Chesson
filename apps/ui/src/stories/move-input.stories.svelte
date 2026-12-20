<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import MoveInput from '#lib/board/MoveInput.svelte';

	const { Story } = defineMeta({
		title: 'Board/MoveInput',
		component: MoveInput,
		argTypes: {
			error: { control: 'text' },
			disabled: { control: 'boolean' }
		},
		// The app resolves to true once Rust has played the move.
		args: { onsubmit: fn(() => true), error: null, disabled: false }
	});
</script>

{#snippet template(args: ComponentProps<typeof MoveInput>)}
	<div class="w-xs">
		<MoveInput {...args} />
	</div>
{/snippet}

<!-- A played move clears the field. -->
<Story
	name="Empty"
	{template}
	play={async ({ args, canvasElement }) => {
		const field = within(canvasElement).getByRole('textbox', { name: 'Type a move' });
		await expect(field).toHaveAccessibleDescription('For example Nf3, exd5, O-O or g1f3.');
		await userEvent.type(field, 'Nf3{Enter}');
		await expect(args.onsubmit).toHaveBeenCalledWith('Nf3');
		await expect(field).toHaveValue('');
	}}
/>

<Story
	name="Error"
	args={{ error: 'Nf6 is not a legal move in this position.' }}
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const field = canvas.getByRole('textbox', { name: 'Type a move' });
		await expect(field).toBeInvalid();
		await expect(field).toHaveAccessibleDescription(
			'For example Nf3, exd5, O-O or g1f3. Nf6 is not a legal move in this position.'
		);
		await expect(canvas.getByRole('alert')).toHaveTextContent('Nf6 is not a legal move');
	}}
/>

<Story
	name="Disabled"
	args={{ disabled: true }}
	{template}
	play={async ({ args, canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('textbox', { name: 'Type a move' })).toBeDisabled();
		await expect(canvas.getByRole('button', { name: 'Play' })).toBeDisabled();
		await userEvent.tab();
		await expect(args.onsubmit).not.toHaveBeenCalled();
	}}
/>
