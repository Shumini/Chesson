<script module lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { animationsSettled } from './helpers.ts';

	const { Story } = defineMeta({
		title: 'Components/Dropdown menu',
		render: template,
		args: { onAction: fn() }
	});

	async function openMenu(canvasElement: HTMLElement): Promise<HTMLElement> {
		within(canvasElement).getByRole('button', { name: 'Game actions' }).focus();
		await userEvent.keyboard('{Enter}');
		const menu = await screen.findByRole('menu');
		await animationsSettled(document.body);
		return menu;
	}
</script>

{#snippet template(args: { onAction: (action: string) => void })}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button variant="outline" size="icon" aria-label="Game actions" {...props}>
					<EllipsisIcon />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content class="w-3xs">
			<DropdownMenu.Group>
				<DropdownMenu.Label>Game</DropdownMenu.Label>
				<DropdownMenu.Item onSelect={() => args.onAction('copy-pgn')}>
					Copy PGN<DropdownMenu.Shortcut>Ctrl C</DropdownMenu.Shortcut>
				</DropdownMenu.Item>
				<DropdownMenu.Item onSelect={() => args.onAction('copy-fen')}>Copy FEN</DropdownMenu.Item>
				<DropdownMenu.Item disabled>Share link</DropdownMenu.Item>
			</DropdownMenu.Group>
			<DropdownMenu.Separator />
			<DropdownMenu.CheckboxItem checked>Show coordinates</DropdownMenu.CheckboxItem>
			<DropdownMenu.Separator />
			<DropdownMenu.RadioGroup value="classic">
				<DropdownMenu.GroupHeading>Pieces</DropdownMenu.GroupHeading>
				<DropdownMenu.RadioItem value="classic">Classic</DropdownMenu.RadioItem>
				<DropdownMenu.RadioItem value="modern">Modern</DropdownMenu.RadioItem>
			</DropdownMenu.RadioGroup>
			<DropdownMenu.Separator />
			<DropdownMenu.Item variant="destructive" onSelect={() => args.onAction('delete')}>
				Delete game
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{/snippet}

<Story name="Closed" />

<!-- Opened from the keyboard and left open so that the accessibility check scans the menu. -->
<Story
	name="Open"
	play={async ({ canvasElement }) => {
		const menu = await openMenu(canvasElement);
		await expect(within(menu).getByRole('menuitemcheckbox')).toBeChecked();
		await expect(within(menu).getByRole('menuitemradio', { name: 'Classic' })).toBeChecked();
	}}
/>

<Story
	name="Keyboard"
	play={async ({ args, canvasElement }) => {
		const trigger = within(canvasElement).getByRole('button', { name: 'Game actions' });
		const menu = await openMenu(canvasElement);
		// Opening from the keyboard focuses the first item; arrows move between items.
		await expect(within(menu).getByRole('menuitem', { name: /Copy PGN/ })).toHaveFocus();
		await userEvent.keyboard('{ArrowDown}');
		await expect(within(menu).getByRole('menuitem', { name: 'Copy FEN' })).toHaveFocus();
		await userEvent.keyboard('{Enter}');
		await expect(args.onAction).toHaveBeenCalledWith('copy-fen');
		await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
		await expect(trigger).toHaveFocus();
	}}
/>
