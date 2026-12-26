<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { toast } from 'svelte-sonner';
	import { expect, screen, userEvent, waitFor, within } from 'storybook/test';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { animationsSettled } from './helpers.ts';

	const { Story } = defineMeta({
		title: 'Components/Toast',
		// The messages belong to the page, not to the story.
		beforeEach: () => () => void toast.dismiss(),
		parameters: { controls: { disable: true } }
	});

	function showAll() {
		const description = 'Ruy Lopez, 42 moves';
		toast('Game saved', { description });
		toast.success('Game imported', { description });
		toast.info('Engine ready', { description: 'Stockfish, 4 threads' });
		toast.warning('Clock running low', { description: '0:09 left' });
		toast.error('Import failed', { description: 'Line 12 is not valid PGN' });
	}

	/** How long the parts of a message take to change, each once. */
	const durations = () => {
		const parts = document.querySelectorAll(
			'[data-sonner-toaster], [data-sonner-toast], [data-sonner-toast] *'
		);
		const ofPart = (part: Element) => getComputedStyle(part).transitionDuration.split(', ');
		return new Set([...parts].flatMap(ofPart).map((time) => parseFloat(time) * 1000));
	};
</script>

<!-- The app mounts one Toaster in the root layout; this story mounts its own, expanded. -->
<Story
	name="All kinds"
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Show toasts' }));
		await waitFor(() => expect(screen.getByText('Import failed')).toBeVisible());
		await expect(screen.getByText('Game imported')).toBeVisible();
		// No wider than the narrowest panel beside a board, so that it leaves the board free.
		const panel = window.innerHeight < 480 ? 240 : 320;
		await expect(screen.getByText('Game imported').closest('li')!.offsetWidth).toBeLessThanOrEqual(panel);
		// The times of the motion scale, and none for a player who asked for less motion.
		const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const scale = isStill ? [0] : [0, 80, 120, 150, 200, 300];
		await expect([...durations()].filter((time) => !scale.includes(time))).toEqual([]);
		await animationsSettled(document.body);
	}}
	asChild
>
	<Toaster expand visibleToasts={5} duration={Number.POSITIVE_INFINITY} />
	<Button variant="outline" onclick={showAll}>Show toasts</Button>
</Story>

<!-- Verifies: NFR-A11Y-02 -->
<Story
	name="Focus on a message"
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Show toasts' }));
		await waitFor(() => expect(screen.getByText('Import failed')).toBeVisible());
		const message = screen.getByText('Import failed').closest('li')!;
		const before = getComputedStyle(message).boxShadow;
		await userEvent.keyboard('{Tab}');
		message.focus();
		await expect(message).toHaveFocus();
		await waitFor(() => expect(getComputedStyle(message).boxShadow).toMatch(/ 0px 0px 0px 3px/));
		// The ring fades in, and the shadow has its own colour again only after that.
		await animationsSettled(message);
		await expect(getComputedStyle(message).boxShadow).toContain(before);
		await animationsSettled(document.body);
	}}
	asChild
>
	<Toaster expand visibleToasts={5} duration={Number.POSITIVE_INFINITY} />
	<Button variant="outline" onclick={showAll}>Show toasts</Button>
</Story>

<!-- Verifies: NFR-I18N-04 -->
<Story
	name="Text from right to left"
	globals={{ direction: 'rtl' }}
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Show toasts' }));
		await waitFor(() => expect(screen.getByText('Import failed')).toBeVisible());
		await animationsSettled(document.body);
		const { left, right } = screen.getByText('Import failed').closest('li')!.getBoundingClientRect();
		await expect(left).toBeGreaterThanOrEqual(16);
		await expect(right).toBeLessThanOrEqual(window.innerWidth - 16);
		await expect(left).toBeLessThanOrEqual(window.innerWidth - right);
	}}
	asChild
>
	<Toaster expand visibleToasts={5} duration={Number.POSITIVE_INFINITY} />
	<Button variant="outline" onclick={showAll}>Show toasts</Button>
</Story>
