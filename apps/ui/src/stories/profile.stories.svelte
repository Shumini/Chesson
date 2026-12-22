<!-- The player's own names, on the Settings screen. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import MyNamesCard from '#lib/library/MyNamesCard.svelte';

	const { Story } = defineMeta({
		title: 'Library/Your names',
		component: MyNamesCard,
		args: { onmark: fn() }
	});
</script>

<!-- Verifies: FR-IMP-10 -->
<Story
	name="Two names"
	args={{ names: ['Anna Lindqvist', 'anna_l77'] }}
	play={async ({ args, canvasElement }) => {
		const view = within(canvasElement);
		await userEvent.click(view.getByRole('button', { name: 'Remove anna_l77' }));
		await expect(args.onmark).toHaveBeenLastCalledWith('anna_l77', false);
		await userEvent.type(view.getByRole('textbox', { name: 'Name' }), 'A. Lindqvist{Enter}');
		await expect(args.onmark).toHaveBeenLastCalledWith('A. Lindqvist', true);
		await expect(view.getByRole('textbox', { name: 'Name' })).toHaveValue('');
	}}
/>

<Story name="No names yet" args={{ names: [] }} />

<Story name="Error" args={{ names: null, error: 'The library file is damaged.' }} />
