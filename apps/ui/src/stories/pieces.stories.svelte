<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, waitFor } from 'storybook/test';
	import { PIECE_PALETTES, pieceImage, type PieceRole } from '#lib/board/theme.ts';
	import PieceSizes from './PieceSizes.svelte';

	const { Story } = defineMeta({ title: 'Board/Pieces', component: PieceSizes });

	const ROLES: PieceRole[] = ['p', 'n', 'b', 'r', 'q', 'k'];
	const WIDTHS = [24, 32, 33, 48];

	/** Which size of its drawing a piece's file shows at each of these widths: `regular` or `small`. */
	async function sizesShown(url: string): Promise<string[]> {
		const frame = document.createElement('iframe');
		frame.src = url;
		document.body.append(frame);
		try {
			await waitFor(() => expect(frame.contentDocument?.querySelector('.small')).toBeTruthy());
			const isShown = (size: string) =>
				getComputedStyle(frame.contentDocument!.querySelector(`.${size}`)!).display !== 'none';
			return WIDTHS.map((width) => {
				frame.style.width = frame.style.height = `${width}px`;
				return ['regular', 'small'].filter(isShown).join(' and ');
			});
		} finally {
			frame.remove();
		}
	}
</script>

<!--
	Squares of 32 px and less take the small size of Chesson Regular: a heavier outline, no lines inside, one highlight
	and no cast shadow.
-->
<!-- Verifies: FR-UI-05 -->
<Story
	name="Sizes"
	asChild
	play={async ({ canvasElement }) => {
		for (const box of canvasElement.querySelectorAll<HTMLElement>('[data-size]')) {
			const board = box.querySelector('cg-board')!;
			await waitFor(() => expect(board.getBoundingClientRect().width).toBe(8 * Number(box.dataset.size)));
		}
		const files = PIECE_PALETTES.flatMap((palette) =>
			ROLES.flatMap((role) => [
				pieceImage('chesson-regular', palette, 'w', role),
				pieceImage('chesson-regular', palette, 'b', role)
			])
		);
		for (const sizes of await Promise.all(files.map(sizesShown)))
			await expect(sizes).toEqual(['small', 'small', 'regular', 'regular']);
	}}
>
	<PieceSizes />
</Story>
