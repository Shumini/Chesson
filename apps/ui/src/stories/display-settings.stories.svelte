<!-- Colour theme, text size and density, on the Settings screen. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, screen, userEvent, waitFor, within } from 'storybook/test';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { appearance } from '#lib/design/appearance.svelte.ts';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import FollowsTheme from './FollowsTheme.svelte';
	import { animationsSettled } from './helpers.ts';

	const reset = () => {
		appearance.textSize = null;
		appearance.density = 'comfortable';
	};

	const { Story } = defineMeta({
		title: 'Settings/Display',
		component: DisplayCard,
		beforeEach: () => {
			reset();
			return reset;
		}
	});

	async function choose(canvasElement: HTMLElement, setting: RegExp, option: string) {
		await userEvent.click(within(canvasElement).getByRole('button', { name: setting }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: option }));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await animationsSettled(document.body);
	}
</script>

<!-- Verifies: FR-APP-09, FR-UI-09 -->
<Story
	name="Colour theme"
	asChild
	play={async ({ canvasElement }) => {
		const root = document.documentElement;
		await choose(canvasElement, /^Colour theme/, 'High contrast');
		await waitFor(() => expect(root.dataset.contrast).toBe('more'));
		await choose(canvasElement, /^Colour theme/, 'Dark');
		await waitFor(() => expect(root).toHaveClass('dark'));
		// More contrast is then up to the system.
		await expect(root.dataset.contrast).toBe(
			matchMedia('(prefers-contrast: more)').matches ? 'more' : 'normal'
		);
		await choose(canvasElement, /^Colour theme/, 'Light');
		await waitFor(() => expect(root).not.toHaveClass('dark'));
	}}
>
	<FollowsTheme><DisplayCard /></FollowsTheme>
</Story>

<!-- Verifies: FR-APP-09 -->
<Story
	name="Text size"
	play={async ({ canvasElement }) => {
		const heading = within(canvasElement).getByText('Display');
		const height = () => heading.getBoundingClientRect().height;
		const normal = height();
		await choose(canvasElement, /^Text size/, '150%');
		await expect(height()).toBeCloseTo(normal * 1.5, 0);
		await expect(within(canvasElement).getByRole('button', { name: /^Text size/ })).toHaveTextContent('150%');
		await choose(canvasElement, /^Text size/, 'System (100%)');
		await expect(height()).toBe(normal);
	}}
/>

<!-- Verifies: FR-APP-09 -->
<Story
	name="Compact"
	tags={['pointer']}
	asChild
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByRole('button', { name: 'Import games' }).offsetHeight).toBe(40);
		await choose(canvasElement, /^Density/, 'Compact');
		await expect(view.getByRole('button', { name: 'Import games' }).offsetHeight).toBe(28);
		await expect(view.getByRole('button', { name: /^Density/ }).offsetHeight).toBe(28);
		const card = view.getByText('A card').closest('[data-slot="card"]')!;
		await expect(getComputedStyle(card).paddingTop).toBe('16px');
	}}
>
	<div class="grid gap-4">
		<DisplayCard />
		<Card.Root><Card.Content>A card</Card.Content></Card.Root>
		<Button size="lg">Import games</Button>
	</div>
</Story>

<!-- A finger needs the large sizes. -->
<!-- Verifies: FR-APP-09, NFR-A11Y-06 -->
<Story
	name="Compact on a touch screen"
	play={async ({ canvasElement }) => {
		appearance.density = 'compact';
		const touch = matchMedia('(pointer: coarse)').matches;
		const view = within(canvasElement);
		await expect(view.queryAllByRole('button', { name: /^Density/ })).toHaveLength(touch ? 0 : 1);
		await expect(view.getByRole('button', { name: /^Text size/ }).offsetHeight).toBe(touch ? 48 : 28);
	}}
/>
