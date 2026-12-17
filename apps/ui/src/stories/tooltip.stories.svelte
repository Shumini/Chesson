<script module lang="ts">
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, userEvent, waitFor, within } from 'storybook/test';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Kbd } from '#lib/components/ui/kbd/index.ts';
	import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
	import { animationsSettled } from './helpers.ts';

	const { Story } = defineMeta({
		title: 'Components/Tooltip',
		render: template,
		argTypes: {
			side: { control: 'inline-radio', options: ['top', 'right', 'bottom', 'left'] }
		},
		args: { side: 'top' }
	});
</script>

{#snippet template(args: { side: 'top' | 'right' | 'bottom' | 'left' })}
	<Tooltip.Provider>
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<Button variant="outline" size="icon" aria-label="Flip board" {...props}>
						<FlipVerticalIcon />
					</Button>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content side={args.side}>
				Flip board <Kbd>F</Kbd>
			</Tooltip.Content>
		</Tooltip.Root>
	</Tooltip.Provider>
{/snippet}

<Story name="Closed" />

<!-- Opened from the keyboard and left open so that the accessibility check scans it. -->
<Story
	name="Open on focus"
	play={async ({ canvasElement }) => {
		const trigger = within(canvasElement).getByRole('button', { name: 'Flip board' });
		await userEvent.tab();
		await expect(trigger).toHaveFocus();
		// Bits UI links the open tooltip to its trigger with aria-describedby.
		await waitFor(() => expect(trigger).toHaveAccessibleDescription('Flip board F'));
		await animationsSettled(document.body);
	}}
/>

<Story
	name="Hover and dismiss"
	play={async ({ canvasElement }) => {
		const trigger = within(canvasElement).getByRole('button', { name: 'Flip board' });
		await userEvent.hover(trigger);
		await waitFor(() => expect(trigger).toHaveAccessibleDescription('Flip board F'));
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(trigger).not.toHaveAttribute('aria-describedby'));
	}}
/>

<Story name="Bottom" args={{ side: 'bottom' }} />
