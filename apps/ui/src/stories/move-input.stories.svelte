<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import { START } from '#lib/analyze/setup.svelte.ts';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';

	const move = (san: string, uci: string) => ({
		san,
		uci,
		from: uci.slice(0, 2),
		to: uci.slice(2, 4),
		promotion: null
	});
	const KNIGHTS = [move('Nbd2', 'b1d2'), move('Nfd2', 'f3d2')];
	const AFTER_E4 = 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1';
	const position = $state({ fen: START });
	const onplay = fn(() => Promise.resolve());

	const { Story } = defineMeta({
		title: 'Board/MoveInput',
		component: MoveInput,
		argTypes: { disabled: { control: 'boolean' } },
		args: { fen: START, suggest: async () => [move('Nf3', 'g1f3')], onplay, disabled: false },
		beforeEach: () => {
			onplay.mockClear();
			position.fen = START;
		}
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
		// Chosen with the keys and played with the button.
		await userEvent.type(field, 'Nd2');
		await userEvent.keyboard('{ArrowDown}{ArrowDown}');
		await userEvent.click(canvas.getByRole('button', { name: 'Play' }));
		await expect(onplay).toHaveBeenLastCalledWith('f3d2');
		// With the mouse, for the picture with the list open.
		await userEvent.type(field, 'Nd2');
		await userEvent.click(await canvas.findByRole('option', { name: 'Nbd2' }));
		await expect(onplay).toHaveBeenLastCalledWith('b1d2');
		await userEvent.type(field, 'Nd2');
	}}
/>

<!-- The same text means other moves once something was played on the board. -->
<Story
	name="Another position"
	args={{ suggest: async (fen) => (fen === START ? KNIGHTS : [move('Nd7', 'b8d7')]) }}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const field = canvas.getByRole('combobox', { name: 'Type a move' });
		await userEvent.type(field, 'N');
		await expect(await canvas.findAllByRole('option')).toHaveLength(2);
		await userEvent.click(canvas.getByRole('button', { name: 'Move on the board' }));
		await expect(onplay).not.toHaveBeenCalled();
		await userEvent.click(field);
		await userEvent.keyboard('{ArrowDown}{Enter}');
		await expect(onplay).toHaveBeenCalledWith('b8d7');
	}}
>
	{#snippet template(args)}
		<div class="mt-16 grid w-xs gap-4">
			<MoveInput {...args} fen={position.fen} />
			<Button variant="outline" onclick={() => (position.fen = AFTER_E4)}>Move on the board</Button>
		</div>
	{/snippet}
</Story>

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
