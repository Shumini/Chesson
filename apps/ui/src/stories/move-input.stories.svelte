<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import MoveInput from '#lib/board/MoveInput.svelte';

	const move = (san: string, uci: string) => ({
		san,
		uci,
		from: uci.slice(0, 2),
		to: uci.slice(2, 4),
		promotion: null
	});
	const KNIGHTS = [move('Nbd2', 'b1d2'), move('Nfd2', 'f3d2')];
	const onplay = fn(() => Promise.resolve());

	const { Story } = defineMeta({
		title: 'Board/MoveInput',
		component: MoveInput,
		argTypes: { disabled: { control: 'boolean' } },
		args: { suggest: async () => [move('Nf3', 'g1f3')], onplay, disabled: false },
		beforeEach: () => void onplay.mockClear()
	});
</script>

{#snippet template(args: ComponentProps<typeof MoveInput>)}
	<div class="mt-16 w-xs">
		<MoveInput {...args} />
	</div>
{/snippet}

<!-- The only move that fits is played. Verifies: FR-ANA-09 -->
<Story
	name="Empty"
	{template}
	play={async ({ canvasElement }) => {
		const field = within(canvasElement).getByRole('combobox', { name: 'Type a move' });
		await expect(field).toHaveAccessibleDescription('Such as Nf3, O-O or g1f3');
		await userEvent.type(field, 'Nf3{Enter}');
		await expect(onplay).toHaveBeenCalledWith('g1f3');
		await expect(field).toHaveValue('');
		await expect(field).toHaveAttribute('aria-expanded', 'false');
	}}
/>

<!-- Several moves fit, so the player chooses. Verifies: FR-ANA-09 -->
<Story
	name="Several moves"
	args={{ suggest: async () => KNIGHTS }}
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const field = canvas.getByRole('combobox', { name: 'Type a move' });
		await userEvent.type(field, 'Nd2{Enter}');
		await expect(await canvas.findByRole('alert')).toHaveTextContent(
			'2 moves fit. Choose one from the list.'
		);
		await expect(onplay).not.toHaveBeenCalled();
		await expect(canvas.getAllByRole('option').map((option) => option.textContent.trim())).toEqual([
			'Nbd2',
			'Nfd2'
		]);
		await userEvent.keyboard('{ArrowDown}{ArrowDown}');
		await expect(field).toHaveAttribute('aria-activedescendant', canvas.getByText('Nfd2').id);
		await userEvent.keyboard('{Enter}');
		await expect(onplay).toHaveBeenCalledWith('f3d2');
		// With the mouse, for the picture with the list open.
		await userEvent.type(field, 'Nd2');
		await userEvent.click(await canvas.findByRole('option', { name: 'Nbd2' }));
		await expect(onplay).toHaveBeenLastCalledWith('b1d2');
		await userEvent.type(field, 'Nd2');
	}}
/>

<Story
	name="No legal move"
	args={{ suggest: async () => [] }}
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const field = canvas.getByRole('combobox', { name: 'Type a move' });
		await userEvent.type(field, 'Nf6{Enter}');
		await expect(await canvas.findByRole('alert')).toHaveTextContent('Nf6 is not a legal move here.');
		await expect(field).toBeInvalid();
		await expect(field).toHaveValue('Nf6');
	}}
/>

<Story
	name="Disabled"
	args={{ disabled: true }}
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('combobox', { name: 'Type a move' })).toBeDisabled();
		await expect(canvas.getByRole('button', { name: 'Play' })).toBeDisabled();
	}}
/>
