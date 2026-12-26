<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { animationsSettled } from './helpers.ts';

	const { Story } = defineMeta({
		title: 'Components/Dialog',
		render: template,
		args: { onResign: fn() }
	});

	async function openDialog(canvasElement: HTMLElement): Promise<HTMLElement> {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Resign' }));
		const dialog = await screen.findByRole('dialog', { name: 'Resign this game?' });
		await animationsSettled(document.body);
		return dialog;
	}
</script>

{#snippet template(args: { onResign: () => void })}
	<Dialog.Root>
		<Dialog.Trigger>
			{#snippet child({ props })}
				<Button variant="outline" {...props}>Resign</Button>
			{/snippet}
		</Dialog.Trigger>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>Resign this game?</Dialog.Title>
				<Dialog.Description>
					The game is recorded as a loss. You can still review it afterwards.
				</Dialog.Description>
			</Dialog.Header>
			<Dialog.Footer>
				<Dialog.Close>
					{#snippet child({ props })}
						<Button variant="outline" {...props}>Keep playing</Button>
					{/snippet}
				</Dialog.Close>
				<Dialog.Close onclick={() => args.onResign()}>
					{#snippet child({ props })}
						<Button variant="destructive" {...props}>Resign</Button>
					{/snippet}
				</Dialog.Close>
			</Dialog.Footer>
		</Dialog.Content>
	</Dialog.Root>
{/snippet}

<Story name="Closed" />

<!-- Left open so that the accessibility check scans the dialog itself. -->
<Story
	name="Open"
	play={async ({ canvasElement }) => {
		const dialog = await openDialog(canvasElement);
		await expect(dialog).toHaveAccessibleDescription(/recorded as a loss/);
		await expect(within(dialog).getByRole('button', { name: 'Close' })).toBeVisible();
	}}
/>

<Story
	name="Keyboard"
	play={async ({ canvasElement }) => {
		const trigger = within(canvasElement).getByRole('button', { name: 'Resign' });
		const dialog = await openDialog(canvasElement);
		// Focus is trapped in the dialog and starts inside it.
		await waitFor(() => expect(dialog).toContainElement(document.activeElement as HTMLElement));
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
		await expect(trigger).toHaveFocus();
	}}
/>

<Story
	name="Confirm"
	play={async ({ args, canvasElement }) => {
		const dialog = await openDialog(canvasElement);
		await userEvent.click(within(dialog).getByRole('button', { name: 'Resign' }));
		await expect(args.onResign).toHaveBeenCalledOnce();
		await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
	}}
/>
