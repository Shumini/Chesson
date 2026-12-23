<!-- The command palette (FR-APP-04), the shortcuts sheet and the shortcuts themselves (FR-APP-05). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { actionIds, boardKeys, catalogue, type ActionId } from '#lib/actions/catalogue.ts';
	import { actions } from '#lib/actions/registry.svelte.ts';
	import ActionCenterDemo from './ActionCenterDemo.svelte';
	import { animationsSettled } from './helpers.ts';

	const run = fn();

	const { Story } = defineMeta({
		title: 'App/Commands and shortcuts',
		component: ActionCenterDemo,
		args: { run },
		beforeEach: () => {
			run.mockClear();
		}
	});

	async function openPalette() {
		await userEvent.keyboard('{Control>}k{/Control}');
		const dialog = await screen.findByRole('dialog', { name: 'Commands' });
		await animationsSettled(document.body);
		await expect(within(dialog).getByRole('combobox')).toHaveFocus();
		return within(dialog);
	}

	const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
</script>

<!-- Verifies: FR-APP-04 -->
<Story
	name="Every action is in the palette"
	play={async () => {
		// The palette itself is open already.
		const offered = actions.available.filter((id) => id !== 'show-commands');
		const labels = offered.map((id) => catalogue[id].label);
		const all = (await openPalette()).getAllByRole('option').map((option) => option.textContent);
		await expect(labels.length).toBeGreaterThan(20);
		for (const label of labels) await expect(all.filter((text) => text.includes(label))).toHaveLength(1);
		await userEvent.keyboard('{Escape}');
		await closed();
		// One of each group does what it says.
		const ids: ActionId[] = ['go-train', 'import-games', 'flip-board'];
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
		await ran('{Control>}1{/Control}{Control>}2{/Control}{Control>}3{/Control}{Control>}4{/Control}', [
			'go-today',
			'go-review',
			'go-train',
			'go-analyze'
		]);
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
