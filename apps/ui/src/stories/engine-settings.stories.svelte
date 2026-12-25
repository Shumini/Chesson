<!-- The engine on the Settings screen. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import EngineCard from '#lib/analyze/EngineCard.svelte';

	const settings = {
		threads: null,
		hashMb: null,
		automaticThreads: 7,
		automaticHashMb: 2048,
		maxThreads: 8,
		hashSizesMb: [16, 32, 64, 128, 256, 512, 1024, 2048, 4096],
		timeLimitSeconds: 30,
		timeLimitsSeconds: [10, 30, 60, 300, 900]
	};
	const onchange = fn();

	const { Story } = defineMeta({
		title: 'Settings/Engine',
		component: EngineCard,
		args: { settings, onchange }
	});
</script>

<!-- Verifies: FR-ANA-01, FR-APP-09, NFR-SAFE-01 -->
<Story
	name="Automatic"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: /Processor threads.*Automatic \(7\)/ }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '4' }));
		await expect(onchange).toHaveBeenLastCalledWith({ threads: 4, hashMb: null, timeLimitSeconds: 30 });
		await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
		await userEvent.click(
			canvas.getByRole('button', { name: /Memory for positions.*Automatic \(2,048 MB\)/ })
		);
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '512 MB' }));
		await expect(onchange).toHaveBeenLastCalledWith({ threads: null, hashMb: 512, timeLimitSeconds: 30 });
		await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
		await userEvent.click(canvas.getByRole('button', { name: /Thinking time.*30 seconds/ }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '5 minutes' }));
		await expect(onchange).toHaveBeenLastCalledWith({ threads: null, hashMb: null, timeLimitSeconds: 300 });
		await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
		await userEvent.click(canvas.getByRole('button', { name: /Thinking time.*30 seconds/ }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: 'No limit' }));
		await expect(onchange).toHaveBeenLastCalledWith({ threads: null, hashMb: null, timeLimitSeconds: null });
		await waitFor(() => expect(screen.queryByRole('menu')).not.toBeInTheDocument());
	}}
/>

<Story name="Chosen" args={{ settings: { ...settings, threads: 2, hashMb: 256, timeLimitSeconds: null } }} />

<Story name="Not saved" args={{ error: 'The disk is full. Free some space, then try again.' }} />
