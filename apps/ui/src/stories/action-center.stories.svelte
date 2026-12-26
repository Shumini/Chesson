<!-- The command palette (FR-APP-04), the shortcuts sheet and the shortcuts themselves (FR-APP-05). -->
<script module lang="ts">
	import type { Channel } from '@tauri-apps/api/core';
	import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { actionIds, boardKeys, catalogue, type ActionId } from '#lib/actions/catalogue.ts';
	import type { Menu, MenuItem } from '#lib/actions/menu-bar.ts';
	import MenuBar from '#lib/actions/MenuBar.svelte';
	import { actions } from '#lib/actions/registry.svelte.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import ShortcutsCard from '#lib/actions/ShortcutsCard.svelte';
	import ActionCenterDemo from './ActionCenterDemo.svelte';
	import { animationsSettled } from './helpers.ts';

	const run = fn();

	const { Story } = defineMeta({
		title: 'App/Commands and shortcuts',
		component: ActionCenterDemo,
		args: { run },
		beforeEach: () => {
			run.mockClear();
			shortcuts.resetAll();
		}
	});

	async function openPalette() {
		await userEvent.keyboard('{Control>}k{/Control}');
		const dialog = await screen.findByRole('dialog', { name: 'Commands' });
		await animationsSettled(document.body);
		await expect(within(dialog).getByRole('combobox')).toHaveFocus();
		return within(dialog);
	}

	/** What Rust was told last, and how it tells the page what was chosen. */
	let menus: Menu[] = [];
	let chosen: Channel<string>;
	function mockMenuBar() {
		menus = [];
		mockIPC((command, args) => {
			if (command === 'watch_menu_bar') ({ chosen } = args as { chosen: Channel<string> });
			if (command === 'show_menu_bar') ({ menus } = args as { menus: Menu[] });
			return null;
		});
		return clearMocks;
	}
	const usable = (items: MenuItem[]): string[] =>
		items.flatMap((item) => {
			if (item.kind === 'menu') return usable(item.items);
			return item.kind === 'action' && item.enabled ? [item.id] : [];
		});
	const usableNow = () => menus.flatMap(({ items }) => usable(items));

	const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
</script>

<!-- Verifies: FR-APP-04 -->
<Story
	name="Every action is in the palette"
	play={async () => {
		// The palette itself is open already.
		const offered = actions.available.filter((id) => id !== 'show-commands');
		const expected = offered.map((id) => [catalogue[id].label, ...(shortcuts.keys(id) ?? [])].join(''));
		const all = (await openPalette()).getAllByRole('option').map((option) => option.textContent);
		await expect(expected.length).toBeGreaterThan(20);
		const withoutSpaces = (texts: string[]) => texts.map((text) => text.replaceAll(/\s/g, ''));
		await expect(withoutSpaces(all)).toEqual(withoutSpaces(expected));
		await userEvent.keyboard('{Escape}');
		await closed();
		// One of each group does what it says.
		const ids: ActionId[] = ['go-train', 'settings-sounds', 'import-games', 'flip-board'];
		for (const id of ids) {
			const palette = await openPalette();
			await userEvent.click(palette.getByRole('option', { name: new RegExp(`^${catalogue[id].label}`) }));
			await waitFor(() => expect(run).toHaveBeenLastCalledWith(id));
			await closed();
		}
		await expect(run).toHaveBeenCalledTimes(ids.length);
		// The two windows of the palette's own.
		let palette = await openPalette();
		await userEvent.click(palette.getByRole('option', { name: /^Keyboard shortcuts/ }));
		await screen.findByRole('dialog', { name: 'Keyboard shortcuts' });
		await animationsSettled(document.body);
		await userEvent.keyboard('{Escape}');
		await closed();
		// The same keys close it.
		await openPalette();
		await userEvent.keyboard('{Control>}k{/Control}');
		await closed();
		await openPalette();
	}}
/>

<!-- Verifies: FR-APP-04 -->
<Story
	name="Fuzzy search"
	play={async () => {
		const palette = await openPalette();
		await userEvent.keyboard('flpbrd');
		await waitFor(() => expect(palette.getAllByRole('option')).toHaveLength(1));
		await expect(palette.getByRole('option')).toHaveTextContent('Flip the board');
		await userEvent.clear(palette.getByRole('combobox'));
		// By another word for it.
		await userEvent.keyboard('undo{Enter}');
		await waitFor(() => expect(run.mock.calls).toEqual([['undo-move']]));
		await closed();
		// The next time it starts from the top again.
		const next = await openPalette();
		await waitFor(() =>
			expect(next.getByRole('option', { name: /^Today/ })).toHaveAttribute('aria-selected', 'true')
		);
	}}
/>

<!-- Verifies: FR-APP-04, FR-APP-05 -->
<Story
	name="Opened by a sign, which the search takes too"
	play={async () => {
		shortcuts.change('show-commands', '.');
		await userEvent.keyboard('.');
		const palette = within(await screen.findByRole('dialog', { name: 'Commands' }));
		await animationsSettled(document.body);
		await expect(palette.getByRole('combobox')).toHaveFocus();
		await userEvent.keyboard('.');
		await expect(palette.getByRole('combobox')).toHaveValue('.');
	}}
/>

<Story
	name="No match"
	play={async () => {
		const palette = await openPalette();
		await userEvent.keyboard('xyzzy');
		await expect(await palette.findByText('No matching commands.')).toBeVisible();
	}}
/>

<Story
	name="Not possible now"
	args={{ disabled: ['undo-move'] }}
	play={async () => {
		const palette = await openPalette();
		await expect(palette.getByRole('option', { name: /^Undo the last/ })).toHaveAttribute(
			'aria-disabled',
			'true'
		);
	}}
/>

<!-- Verifies: FR-APP-05 -->
<Story
	name="Shortcuts sheet"
	play={async () => {
		await userEvent.keyboard('?');
		const sheet = await screen.findByRole('dialog', { name: 'Keyboard shortcuts' });
		await animationsSettled(document.body);
		const names = within(sheet)
			.getAllByRole('term')
			.map((term) => term.textContent);
		const expected = [
			...actionIds.map((id) => catalogue[id]).filter(({ shortcut }) => shortcut),
			...boardKeys
		].map(({ label }) => label);
		await expect(names.toSorted()).toEqual(expected.toSorted());
	}}
/>

<!-- The player gives the import other keys. They work at once, and the sheet and the palette show them. -->
<!-- Verifies: FR-APP-05, NFR-A11Y-02 -->
<Story
	name="Changed shortcuts"
	asChild
	play={async ({ canvasElement }) => {
		const settled = () => animationsSettled(document.body);
		const card = within(canvasElement);
		const row = (name: string) => within(card.getByText(name).closest('li')!);
		const change = () => card.getByRole('button', { name: /^Change the shortcut of “Import games”/ });
		const field = () => card.getByRole('textbox', { name: 'New shortcut of “Import games”' });

		change().focus();
		await userEvent.keyboard('{Enter}');
		await expect(field()).toHaveFocus();
		// Keys that another action has, that belong to the system, or that work the controls.
		await userEvent.keyboard('{Control>}k{/Control}');
		await expect(card.getByRole('alert')).toHaveTextContent(/^“Commands” has this shortcut already/);
		await userEvent.keyboard('{Control>}c{/Control}');
		await expect(card.getByRole('alert')).toHaveTextContent(/^This is a shortcut of the system/);
		await userEvent.keyboard('{Enter}');
		await expect(card.getByRole('alert')).toHaveTextContent(/^This key works the buttons/);
		// Escape ends only the waiting for keys.
		await userEvent.keyboard('{Escape}');
		await expect(change()).toHaveFocus();
		await expect(row('Import games').getByText('O')).toBeVisible();

		await userEvent.click(change());
		await expect(field()).toHaveFocus();
		await userEvent.keyboard('{Control>}i{/Control}');
		await expect(change()).toHaveFocus();
		await expect(card.getByRole('status')).toHaveTextContent('The shortcut of “Import games” is changed.');
		await expect(row('Import games').getByText('I')).toBeVisible();
		// Tab goes past Cancel and leaves without a change.
		await userEvent.keyboard('{Enter}');
		await userEvent.tab();
		await userEvent.tab();
		await expect(card.queryByRole('textbox', { name: /^New shortcut/ })).toBeNull();

		await userEvent.keyboard('{Control>}o{/Control}');
		await expect(run).not.toHaveBeenCalled();
		await userEvent.keyboard('{Control>}i{/Control}');
		await expect(run).toHaveBeenLastCalledWith('import-games');

		const palette = await openPalette();
		await expect(palette.getByRole('option', { name: /^Import games/ })).toHaveTextContent(/CtrlI$/);
		await userEvent.keyboard('{Escape}');
		await closed();
		await userEvent.keyboard('?');
		const sheet = within(await screen.findByRole('dialog', { name: 'Keyboard shortcuts' }));
		await settled();
		await expect(sheet.getByText('Import games').nextElementSibling).toHaveTextContent(/^CtrlI$/);
		await userEvent.keyboard('{Escape}');
		await closed();

		await userEvent.click(
			card.getByRole('button', { name: 'Put back the first shortcut of “Import games”' })
		);
		await expect(shortcuts.of('import-games')).toBe('Mod+O');
		await waitFor(() => expect(change()).toHaveFocus());
	}}
>
	<div class="grid gap-6">
		<ShortcutsCard />
		<ActionCenterDemo {run} />
	</div>
</Story>

<!-- Verifies: FR-APP-05, NFR-A11Y-02 -->
<Story
	name="Shortcuts in Settings"
	asChild
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		const namesIn = (group: string) =>
			within(card.getByRole('region', { name: group }))
				.getAllByRole('listitem')
				.map((row) => row.querySelector('p')!.textContent);
		// Every action is there once, also those without a shortcut.
		const names = card.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent);
		await expect(names).toEqual([
			'Go to',
			'Games',
			'Settings',
			'Moves',
			'Puzzles',
			'Board and analysis',
			'App'
		]);
		const all = actionIds.map((id) => catalogue[id].inGroup ?? catalogue[id].label);
		await expect(names.flatMap(namesIn)).toEqual(all);

		// An action without a shortcut gets one. Keys that need the board say so.
		const hints = () => card.getAllByText('Only while the board has the focus').length;
		const before = hints();
		await userEvent.click(
			card.getByRole('button', { name: 'Add a shortcut for “Copy the analysis as PGN”' })
		);
		await userEvent.keyboard('c');
		const change = () =>
			card.getByRole('button', { name: /^Change the shortcut of “Copy the analysis as PGN”/ });
		await waitFor(() => expect(change()).toHaveFocus());
		await expect(change()).toHaveAccessibleName('Change the shortcut of “Copy the analysis as PGN” C');
		await expect(hints()).toBe(before + 1);
		// The keys read from left to right in every language (NFR-I18N-04).
		await expect(within(change()).getByText('C').parentElement).toHaveAttribute('dir', 'ltr');
		await userEvent.click(
			card.getByRole('button', { name: 'Put back the first shortcut of “Copy the analysis as PGN”' })
		);
		await waitFor(() =>
			expect(
				card.getByRole('button', { name: 'Add a shortcut for “Copy the analysis as PGN”' })
			).toHaveFocus()
		);
		await expect(hints()).toBe(before);

		// Reset all keeps the focus, though there is nothing left to put back.
		const resetAll = card.getByRole('button', { name: 'Reset all' });
		await expect(resetAll).toHaveAttribute('aria-disabled', 'true');
		shortcuts.change('import-games', 'Mod+I');
		shortcuts.change('copy-pgn', 'Mod+J');
		await waitFor(() => expect(resetAll).toHaveAttribute('aria-disabled', 'false'));
		resetAll.focus();
		await userEvent.keyboard('{Enter}');
		await expect(shortcuts.areChanged).toBe(false);
		await expect(card.getByRole('status')).toHaveTextContent('All shortcuts are as they were at first.');
		await waitFor(() => expect(resetAll).toHaveAttribute('aria-disabled', 'true'));
		await expect(resetAll).toHaveFocus();
	}}
>
	<ShortcutsCard />
</Story>

<!-- An action waits for its keys, and says why it refused the last ones. -->
<!-- Verifies: FR-APP-05 -->
<Story
	name="Shortcut refused"
	asChild
	play={async ({ canvasElement }) => {
		shortcuts.change('go-today', 'Mod+I');
		const card = within(canvasElement);
		await userEvent.click(card.getByRole('button', { name: /^Change the shortcut of “Review”/ }));
		await userEvent.keyboard('{Control>}k{/Control}');
		const reason = card.getByRole('alert');
		await expect(reason).toBeVisible();

		// The rows stay where they are while the mouse button is down, or the click would miss.
		const next = card.getByRole('button', { name: /^Change the shortcut of “Train”/ });
		const mouse = userEvent.setup();
		await mouse.pointer({ keys: '[MouseLeft>]', target: next });
		await expect(reason).toBeVisible();
		await mouse.pointer({ keys: '[/MouseLeft]', target: next });
		await expect(card.getByRole('textbox', { name: 'New shortcut of “Train”' })).toHaveFocus();
		await expect(card.getAllByRole('textbox')).toHaveLength(1);
		// A click beside it ends the waiting.
		await userEvent.click(card.getByText('Analyze'));
		await expect(card.queryByRole('textbox')).toBeNull();

		await userEvent.click(card.getByRole('button', { name: /^Change the shortcut of “Review”/ }));
		await userEvent.keyboard('{Control>}k{/Control}');
	}}
>
	<ShortcutsCard />
</Story>

<!-- Verifies: FR-APP-01, FR-APP-05, NFR-A11Y-02 -->
<Story
	name="Shortcuts"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const ran = async (keys: string, ids: ActionId[]) => {
			run.mockClear();
			await userEvent.keyboard(keys);
			await expect(run.mock.calls.flat()).toEqual(ids);
		};
		await ran(
			'{Control>}1{/Control}{Control>}2{/Control}{Control>}3{/Control}{Control>}4{/Control}{Control>}5{/Control}',
			['go-today', 'go-history', 'go-review', 'go-train', 'go-analyze']
		);
		await ran('{Control>},o{/Control}', ['go-settings', 'import-games']);
		// F flips only while the board has the focus (WCAG 2.1.4).
		await ran('f', []);
		await userEvent.click(canvas.getByRole('button', { name: 'Square' }));
		await ran('f{Control>}z{/Control}', ['flip-board', 'undo-move']);
		// A text field keeps its own keys.
		await userEvent.click(canvas.getByRole('textbox'));
		await ran('f?{Control>}z{/Control}', []);
		await expect(canvas.getByRole('textbox')).toHaveValue('f?');
		await ran('{Control>}1{/Control}', ['go-today']);
		// Only taking back moves goes on while the keys are held down.
		const hold = (key: string) =>
			document.body.dispatchEvent(
				new KeyboardEvent('keydown', { key, ctrlKey: true, repeat: true, bubbles: true })
			);
		run.mockClear();
		hold('z');
		hold('o');
		hold('k');
		await expect(run.mock.calls).toEqual([['undo-move']]);
		await expect(screen.queryByRole('dialog')).toBeNull();
		// A window on top keeps them all.
		await openPalette();
		await ran('{Control>}1{/Control}', []);
	}}
/>

<!-- On a Mac. It has no picture, because macOS draws it. Verifies: FR-APP-17 -->
<Story
	name="Menu bar"
	asChild
	beforeEach={mockMenuBar}
	play={async () => {
		const all = actionIds.filter((id) => id !== 'flip-board');
		await waitFor(() => expect(usableNow().toSorted()).toEqual(all.toSorted()));
		chosen.onmessage('import-games');
		await expect(run).toHaveBeenCalledWith('import-games');
		// A window keeps the shortcuts to itself, so nothing can be chosen until it is closed.
		await openPalette();
		await waitFor(() => expect(usableNow()).toEqual([]));
		await userEvent.keyboard('{Escape}');
		await closed();
		await waitFor(() => expect(usableNow()).toHaveLength(all.length));
		await expect(run).toHaveBeenCalledOnce();
	}}
>
	<MenuBar />
	<ActionCenterDemo {run} disabled={['flip-board']} />
</Story>
