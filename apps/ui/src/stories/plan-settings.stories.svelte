<!-- The daily plan on the Settings screen (FR-TOD-01). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import PlanCard from '#lib/today/PlanCard.svelte';

	const onchange = fn();

	const { Story } = defineMeta({
		title: 'Settings/Daily plan',
		component: PlanCard,
		args: { settings: { minutes: 30, tasks: 3 }, onchange }
	});
</script>

<!-- Verifies: FR-TOD-01 -->
<Story
	name="Time and tasks"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Time a day: 30 minutes' }));
		const times = await screen.findAllByRole('menuitemradio');
		await expect(times.map((time) => time.textContent.trim())).toEqual([
			'15 minutes',
			'30 minutes',
			'45 minutes'
		]);
		await userEvent.click(times[0]!);
		await expect(onchange).toHaveBeenLastCalledWith({ minutes: 15, tasks: 3 });
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await userEvent.click(canvas.getByRole('button', { name: 'Tasks a day: 3 tasks' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '5 tasks' }));
		await expect(onchange).toHaveBeenLastCalledWith({ minutes: 30, tasks: 5 });
	}}
/>

<Story name="Not readable" args={{ settings: null, error: 'The library can’t be read.' }} />
