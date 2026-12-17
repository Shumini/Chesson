<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, userEvent, within } from 'storybook/test';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';

	const { Story } = defineMeta({
		title: 'Components/Tabs',
		component: Tabs.Root,
		argTypes: {
			orientation: { control: 'inline-radio', options: ['horizontal', 'vertical'] }
		},
		args: { value: 'moves', orientation: 'horizontal' }
	});
</script>

{#snippet panels()}
	<Tabs.Content value="moves">1. e4 c5 2. Nf3 d6 3. d4</Tabs.Content>
	<Tabs.Content value="analysis">Engine line: 3... cxd4 4. Nxd4 Nf6</Tabs.Content>
	<Tabs.Content value="notes">Prepare against 6. Bg5.</Tabs.Content>
{/snippet}

{#snippet template(args: ComponentProps<typeof Tabs.Root>)}
	<Tabs.Root {...args} class="w-xs">
		<Tabs.List>
			<Tabs.Trigger value="moves">Moves</Tabs.Trigger>
			<Tabs.Trigger value="analysis">Analysis</Tabs.Trigger>
			<Tabs.Trigger value="notes">Notes</Tabs.Trigger>
		</Tabs.List>
		{@render panels()}
	</Tabs.Root>
{/snippet}

<Story
	name="Default"
	{template}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const moves = canvas.getByRole('tab', { name: 'Moves' });
		const analysis = canvas.getByRole('tab', { name: 'Analysis' });
		await expect(moves).toHaveAttribute('aria-selected', 'true');
		await userEvent.click(analysis);
		await expect(analysis).toHaveAttribute('aria-selected', 'true');
		await expect(canvas.getByRole('tabpanel')).toHaveTextContent('Engine line');
		// Arrow keys move between tabs and activate them.
		await userEvent.keyboard('{ArrowRight}');
		const notes = canvas.getByRole('tab', { name: 'Notes' });
		await expect(notes).toHaveFocus();
		await expect(notes).toHaveAttribute('aria-selected', 'true');
	}}
/>

<Story name="Line">
	{#snippet template(args)}
		<Tabs.Root {...args} class="w-xs">
			<Tabs.List variant="line">
				<Tabs.Trigger value="moves">Moves</Tabs.Trigger>
				<Tabs.Trigger value="analysis">Analysis</Tabs.Trigger>
				<Tabs.Trigger value="notes">Notes</Tabs.Trigger>
			</Tabs.List>
			{@render panels()}
		</Tabs.Root>
	{/snippet}
</Story>

<Story name="Vertical" args={{ orientation: 'vertical' }} {template} />

<Story
	name="Disabled tab"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.getByRole('tab', { name: 'Notes' })).toBeDisabled();
	}}
>
	{#snippet template(args)}
		<Tabs.Root {...args} class="w-xs">
			<Tabs.List>
				<Tabs.Trigger value="moves">Moves</Tabs.Trigger>
				<Tabs.Trigger value="analysis">Analysis</Tabs.Trigger>
				<Tabs.Trigger value="notes" disabled>Notes</Tabs.Trigger>
			</Tabs.List>
			{@render panels()}
		</Tabs.Root>
	{/snippet}
</Story>
