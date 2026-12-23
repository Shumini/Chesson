<!-- Sounds on the Settings screen. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fireEvent, userEvent, within } from 'storybook/test';
	import SoundsCard from '#lib/sounds/SoundsCard.svelte';
	import { sounds } from '#lib/sounds/sounds.svelte.ts';

	const { Story } = defineMeta({ title: 'Settings/Sounds', component: SoundsCard });
</script>

<!-- Verifies: FR-UI-08, FR-APP-09 -->
<Story
	name="On"
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		// Only these (FR-UI-08). The low-time sound comes with the clock.
		await expect(view.getAllByRole('switch')).toHaveLength(4);
		await userEvent.click(view.getByRole('switch', { name: 'Captures' }));
		await expect(sounds.current).toMatchObject({ on: true, move: true, capture: false, check: true });

		const volume = view.getByRole<HTMLInputElement>('slider', { name: 'Volume' });
		await fireEvent.input(volume, { target: { value: '25' } });
		await fireEvent.change(volume);
		await expect(sounds.current.volume).toBe(25);
		await expect(volume).toHaveAttribute('aria-valuetext', '25%');
	}}
/>

<!-- One switch for all of them. It leaves the others as they are. -->
<!-- Verifies: FR-UI-08 -->
<Story
	name="Off"
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await userEvent.click(view.getByRole('switch', { name: 'Play sounds' }));
		await expect(sounds.current).toMatchObject({ on: false, move: true, capture: true, check: true });
		await expect(view.getByRole('slider', { name: 'Volume' })).toBeDisabled();
		for (const name of ['Moves', 'Captures', 'Checks'])
			await expect(view.getByRole('switch', { name })).toBeDisabled();
	}}
/>
