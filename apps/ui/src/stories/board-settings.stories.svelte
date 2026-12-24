<!-- Boards and pieces on the Settings screen, beside a board that reads them. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import BoardCard from '#lib/board/BoardCard.svelte';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { appearance } from '#lib/design/appearance.svelte.ts';
	import SetupBoard from '#lib/analyze/SetupBoard.svelte';
	import { Setup } from '#lib/analyze/setup.svelte.ts';
	import { START } from './chessboard-positions.ts';

	const { Story } = defineMeta({ title: 'Settings/Board and pieces', component: BoardCard });

	const onmove = fn();

	const setup = new Setup();
	setup.put('e2', { color: 'w', role: 'P' });

	async function choose(canvasElement: HTMLElement, setting: RegExp, option: string) {
		await userEvent.click(within(canvasElement).getByRole('button', { name: setting }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: option }));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
	}
</script>

<!-- Verifies: FR-APP-09, FR-UI-01, FR-UI-05 -->
<Story
	name="Previews"
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		const boards = within(view.getByRole('group', { name: 'Board' }));
		// Diagram is for exports (FR-UI-10).
		await expect(
			boards.getAllByRole('radio').map((radio) => radio.closest('label')?.textContent.trim())
		).toEqual(['Tournament', 'Maple', 'Lagoon', 'Heather', 'Stone', 'High contrast']);
		await expect(boards.getByRole('radio', { name: 'Tournament' })).toBeChecked();

		// The previews of the pieces stand on the chosen board, and those of the boards have the chosen pieces.
		await userEvent.click(boards.getByRole('radio', { name: 'Maple' }));
		const pieces = within(view.getByRole('group', { name: 'Pieces' }));
		const preview = (radio: HTMLElement) => radio.closest('label')!.querySelector('[data-board]')!;
		await expect(preview(pieces.getByRole('radio', { name: 'cburnett' }))).toHaveAttribute(
			'data-board',
			'maple'
		);
		await userEvent.click(view.getByRole('radio', { name: 'Pearl and graphite' }));
		await expect(preview(boards.getByRole('radio', { name: 'Stone' })).querySelector('img')).toHaveAttribute(
			'src',
			expect.stringContaining('pearl-graphite')
		);

		// cburnett has no palettes.
		await userEvent.click(pieces.getByRole('radio', { name: 'cburnett' }));
		await expect(view.queryByRole('group', { name: 'Colours of the pieces' })).toBeNull();
		await userEvent.click(pieces.getByRole('radio', { name: 'Chesson Regular' }));
		await expect(view.getByRole('radio', { name: 'Pearl and graphite' })).toBeChecked();
	}}
/>

<!-- Every board changes at once: the one in play, and the one of the position editor. -->
<!-- Verifies: FR-APP-09, FR-UI-01, FR-UI-05 -->
<Story
	name="Every board reads them"
	asChild
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		const boards = [...canvasElement.querySelectorAll<HTMLElement>('[data-slot="chessboard"]')];
		await expect(boards).toHaveLength(2);
		const coordinates = () => boards.map((board) => getComputedStyle(board.querySelector('coords')!).display);
		await expect(coordinates()).not.toContain('none');

		await userEvent.click(view.getByRole('radio', { name: 'Lagoon' }));
		await userEvent.click(view.getByRole('radio', { name: 'cburnett' }));
		await userEvent.click(view.getByRole('switch', { name: 'Coordinates' }));
		for (const board of boards) {
			await expect(board.parentElement).toHaveAttribute('data-board', 'lagoon');
			const pawn = board.querySelector('cg-board piece.pawn.white')!;
			await expect(getComputedStyle(pawn).backgroundImage).toContain('/pieces/cburnett/wP.svg');
		}
		await expect(coordinates()).toEqual(['none', 'none']);
	}}
>
	<div class="grid gap-6">
		<div class="w-lg"><Chessboard fen={START.fen} viewOnly /></div>
		<div class="w-lg"><SetupBoard {setup} orientation="w" /></div>
		<BoardCard />
	</div>
</Story>

<!-- Verifies: FR-APP-09, FR-APP-16 -->
<Story
	name="Keyboard moves for a player who only drags"
	asChild
	play={async ({ canvasElement }) => {
		await choose(canvasElement, /^Moving pieces/, 'Drag only');
		await expect(boardLook.current.moveMethod).toBe('drag');
		within(canvasElement).getByRole('gridcell', { name: /^e2\b/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowUp}{ArrowUp}{Enter}');
		await waitFor(() => expect(onmove).toHaveBeenLastCalledWith('e2', 'e4', undefined));
	}}
>
	<div class="grid gap-6">
		<div class="w-md"><Chessboard fen={START.fen} dests={START.dests} {onmove} /></div>
		<BoardCard />
	</div>
</Story>

<!-- Verifies: FR-APP-09, FR-UI-07 -->
<Story
	name="Animation speed"
	asChild
	play={async ({ canvasElement }) => {
		const board = canvasElement.querySelector('[data-slot="chessboard"] cg-board')!;
		const duration = () => getComputedStyle(board).getPropertyValue('--duration-piece');
		await expect(duration()).toBe('150ms');
		await choose(canvasElement, /^Animation speed/, 'Slow');
		await expect(duration()).toBe('300ms');
		await choose(canvasElement, /^Animation speed/, 'Off');
		await expect(duration()).toBe('0ms');
	}}
>
	<div class="grid gap-6">
		<div class="w-md"><Chessboard fen={START.fen} viewOnly /></div>
		<BoardCard />
	</div>
</Story>

<!-- In high contrast every board is High contrast, so the card says why the previews look alike. -->
<Story
	name="High contrast chosen"
	play={async ({ canvasElement }) => {
		appearance.theme = 'contrast';
		await expect(
			await within(canvasElement).findByText(
				'While the app is in high contrast, every board is High contrast.'
			)
		).toBeVisible();
	}}
/>
