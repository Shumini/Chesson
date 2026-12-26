<!-- The questions for a new player (UF-01). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, screen, userEvent, within } from 'storybook/test';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { SiteDto as Site } from '#lib/bindings.ts';
	import type { Answers } from '#lib/first-start/first-start.svelte.ts';
	import FirstStartScreen from '#lib/first-start/FirstStartScreen.svelte';
	import type { Answer } from '#lib/first-start/name-check.svelte.ts';

	const onfinish = fn((_: Answers): Promise<string | null> => Promise.resolve(null));
	const onask = fn((site: Site, name: string): Promise<Answer> => {
		if (name === 'anna_l77') return Promise.resolve({ kind: 'found', name: 'Anna_L77' });
		if (name === 'slow') return new Promise(() => {});
		return Promise.resolve(
			site === 'chesscom'
				? { kind: 'missing', reason: `Chess.com has no player named “${name}”.` }
				: { kind: 'unknown', reason: 'Lichess can’t be reached. Check your connection.' }
		);
	});

	const { Story } = defineMeta({
		title: 'First start/Screen',
		component: FirstStartScreen,
		args: { onask, onfinish },
		globals: { viewport: { value: 'desktop' } },
		parameters: { layout: 'fullscreen' },
		beforeEach: () => {
			onask.mockClear();
			onfinish.mockClear();
		}
	});

	const press = async (name: string) => userEvent.click(await screen.findByRole('button', { name }));
	const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
	/** The main thing to do. There is exactly one on each screen (NFR-USE-05). */
	const mainButton = () =>
		Array.from(document.querySelectorAll('[data-slot=button]'))
			.filter((button) => button.className.includes('bg-primary '))
			.map((button) => button.textContent.trim());

	async function toAccounts() {
		await press('Continue');
		await expect(await heading('Where do you play?')).toHaveFocus();
	}

	async function toGoals() {
		await toAccounts();
		await press('Skip');
		await expect(await heading('How do you want to train?')).toHaveFocus();
	}
</script>

{#snippet template(args: ComponentProps<typeof FirstStartScreen>)}
	<div class="h-screen"><FirstStartScreen {...args} /></div>
{/snippet}

<Story
	name="Welcome"
	{template}
	play={async () => {
		await expect(await heading(`Welcome to ${APP_NAME}`)).toBeVisible();
		await expect(mainButton()).toEqual(['Continue']);
	}}
/>

<!-- Verifies: FR-APP-02 -->
<Story
	name="Skipping everything"
	{template}
	play={async () => {
		await toGoals();
		await expect(onask).not.toHaveBeenCalled();
		await press('Skip');
		// Three screens, and Today comes next.
		await expect(onfinish.mock.calls).toEqual([[{ names: [], goals: null }]]);
	}}
/>

<!-- Verifies: UF-01 -->
<Story
	name="Names"
	{template}
	play={async () => {
		await toAccounts();
		await expect(mainButton()).toEqual(['Skip']);
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Lichess' }), 'anna_l77');
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Chess.com' }), 'annna');
		await expect(mainButton()).toEqual(['Continue']);
		await expect(await screen.findByText('Found Anna_L77')).toBeVisible();
		await expect(await screen.findByText('Chess.com has no player named “annna”.')).toBeVisible();
		await expect(screen.getByRole('textbox', { name: 'Your name at Chess.com' })).toBeInvalid();
		await expect(screen.getByRole('button', { name: 'Continue' })).toBeEnabled();
	}}
/>

<!-- No games come for a name that nobody has. -->
<Story
	name="Only a wrong name"
	{template}
	play={async () => {
		await toAccounts();
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Chess.com' }), 'annna');
		await screen.findByText('Chess.com has no player named “annna”.');
		await press('Continue');
		await expect(await screen.findByText(/ downloads its puzzles .* about 22 MB/)).toBeVisible();
	}}
/>

<Story
	name="A site out of reach"
	{template}
	play={async () => {
		await toAccounts();
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Chess.com' }), 'slow');
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Lichess' }), 'ben');
		await expect(await screen.findByText('Looking for slow…')).toBeVisible();
		await expect(
			await screen.findByText(/^Lichess can’t be reached\..* tries again when you start\.$/)
		).toBeVisible();
	}}
/>

<!-- Verifies: FR-APP-02, FR-APP-03 -->
<Story
	name="Goals"
	{template}
	play={async () => {
		await toAccounts();
		await userEvent.type(screen.getByRole('textbox', { name: 'Your name at Chess.com' }), 'anna_l77');
		await screen.findByText('Found Anna_L77');
		await userEvent.keyboard('{Enter}');
		await heading('How do you want to train?');
		const rating = within(screen.getByRole('radiogroup', { name: 'Your rating, roughly' }));
		const time = within(screen.getByRole('radiogroup', { name: 'Time a day' }));
		await expect(rating.getByRole('radio', { name: '1200 to 1600' })).toBeChecked();
		await expect(time.getByRole('radio', { name: '30 minutes' })).toBeChecked();
		await expect(screen.getByText(/downloads your games and its puzzles .* about 22 MB/)).toBeVisible();
		// Back keeps what was typed.
		await press('Back');
		await expect(await screen.findByRole('textbox', { name: 'Your name at Chess.com' })).toHaveValue(
			'anna_l77'
		);
		await press('Continue');
		await userEvent.click(await screen.findByRole('radio', { name: '1600 to 2000' }));
		await userEvent.click(screen.getByRole('radio', { name: '45 minutes' }));
		await expect(mainButton()).toEqual(['Start']);
		await press('Start');
		await expect(onfinish.mock.calls).toEqual([
			[
				{
					names: [{ site: 'chesscom', name: 'Anna_L77' }],
					goals: { strength: 'below2000', minutes: 45 }
				}
			]
		]);
	}}
/>

<Story
	name="Not saved"
	args={{ onfinish: () => Promise.resolve('The disk is full. Free some space and try again.') }}
	{template}
	play={async () => {
		await toGoals();
		await press('Start');
		await expect(await screen.findByRole('alert')).toHaveTextContent('The disk is full.');
		await expect(await screen.findByRole('button', { name: 'Start' })).toBeEnabled();
	}}
/>
