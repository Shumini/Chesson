<!-- Updates of the app: their settings, the notice, and what is new (FR-LIC-05, FR-LIC-06, UF-15). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import NewsDialog from '#lib/updates/NewsDialog.svelte';
	import { allNews } from '#lib/updates/news.ts';
	import { offerRestart, withdrawOffer } from '#lib/updates/notice.ts';
	import { updates, type UpdateState } from '#lib/updates/updates.svelte.ts';
	import UpdatesCard from '#lib/updates/UpdatesCard.svelte';
	import { animationsSettled } from './helpers.ts';
	import { UPDATES } from './updates.ts';

	const events = {
		onlook: fn(),
		ondownload: fn(),
		onrestart: fn(),
		onautomatic: fn(),
		onchannel: fn(),
		onpage: fn(),
		onnews: fn()
	};
	const onclose = fn();

	const { Story } = defineMeta({
		title: 'Settings/Updates',
		component: UpdatesCard,
		args: { state: UPDATES, version: '0.1.0', ...events },
		beforeEach: () => {
			for (const event of [...Object.values(events), onclose]) event.mockClear();
		}
	});

	const as = (change: Partial<UpdateState>) => ({ state: { ...UPDATES, ...change } });
	const button = (canvasElement: HTMLElement, name: string) =>
		within(canvasElement).getByRole('button', { name });
	const status = (canvasElement: HTMLElement) => within(canvasElement).getByRole('status');
</script>

<!-- Verifies: FR-LIC-05, FR-LIC-06 -->
<Story
	name="Up to date"
	play={async ({ canvasElement }) => {
		const card = within(canvasElement);
		await expect(status(canvasElement)).toHaveTextContent('Chesson 0.1.0 is the newest version.');
		await expect(card.getByText('Last looked for on 26 Dec 2026, 09:30')).toBeVisible();
		await userEvent.click(button(canvasElement, 'Look for updates'));
		await expect(events.onlook).toHaveBeenCalledOnce();
		await userEvent.click(card.getByRole('switch', { name: 'Automatic updates' }));
		await expect(events.onautomatic).toHaveBeenCalledWith(false);
		await expect(card.getByRole('radio', { name: 'Beta' })).toBeChecked();
		await userEvent.click(card.getByRole('radio', { name: 'Stable' }));
		await expect(events.onchannel).toHaveBeenCalledWith('stable');
		await userEvent.click(button(canvasElement, "What's new"));
		await expect(events.onnews).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Not looked yet"
	args={as({ stage: { kind: 'none' }, lookedAt: null })}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent('You have Chesson 0.1.0.');
	}}
/>

<Story
	name="Looking"
	args={as({ stage: { kind: 'looking' } })}
	play={async ({ canvasElement }) => {
		await expect(button(canvasElement, 'Look for updates')).toBeDisabled();
	}}
/>

<!-- Verifies: FR-LIC-06 -->
<Story
	name="Turned off, one is available"
	args={as({ automatic: false, stage: { kind: 'available', version: '0.2.0' } })}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent('Chesson 0.2.0 is available.');
		await userEvent.click(button(canvasElement, 'Download'));
		await expect(events.ondownload).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Downloading"
	args={as({ stage: { kind: 'downloading', version: '0.2.0', percent: 42 } })}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent('Downloading Chesson 0.2.0: 42%');
	}}
/>

<!-- Verifies: FR-LIC-05, UF-15 -->
<Story
	name="Ready"
	args={as({ stage: { kind: 'ready', version: '0.2.0' } })}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent(
			'It is installed when Chesson starts the next time.'
		);
		await userEvent.click(button(canvasElement, 'Restart now'));
		await expect(events.onrestart).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Ready, needs a password"
	args={as({ needsPermission: true, stage: { kind: 'ready', version: '0.2.0' } })}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent(
			'Your system asks for your password to install it.'
		);
	}}
/>

<!-- Verifies: FR-LIC-05, UF-15 -->
<Story
	name="Not from its makers"
	args={as({
		failed: '0.2.0',
		problem: 'The update is damaged or not from the makers of Chesson. It was deleted.'
	})}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).getByRole('alert')).toHaveTextContent('not from the makers');
		await userEvent.click(button(canvasElement, 'Get it from GitHub'));
		await expect(events.onpage).toHaveBeenCalledOnce();
		await userEvent.click(button(canvasElement, 'Download'));
		await expect(events.ondownload).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Can't be reached"
	args={as({
		stage: { kind: 'none' },
		problem: "The updates can't be reached right now: the connection broke off"
	})}
	play={async ({ canvasElement }) => {
		await expect(status(canvasElement)).toHaveTextContent('You have Chesson 0.1.0.');
		await expect(within(canvasElement).getByRole('alert')).toBeVisible();
	}}
/>

<Story
	name="Copy that doesn't update itself"
	args={as({ isPossible: false })}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).queryByRole('switch')).toBeNull();
		await userEvent.click(button(canvasElement, 'Get it from GitHub'));
		await expect(events.onpage).toHaveBeenCalledOnce();
	}}
/>

<!-- Verifies: UF-15, FR-LIC-06 -->
<Story
	name="Notice"
	asChild
	beforeEach={() => withdrawOffer}
	play={async () => {
		offerRestart('0.2.0');
		const notice = await screen.findByText('Update ready, installs on restart');
		await animationsSettled(document.body);
		await expect(screen.getByRole('button', { name: 'Restart now' })).toBeVisible();
		await userEvent.click(screen.getByRole('button', { name: 'Later' }));
		await waitFor(() => expect(notice).not.toBeInTheDocument());
		await expect(updates.isRestarting).toBe(false);
		// The player knows of this one, and hears of the next one.
		offerRestart('0.2.0');
		offerRestart('0.2.1');
		await waitFor(() => expect(screen.getByText('Chesson 0.2.1')).toBeVisible());
		await expect(screen.queryByText('Chesson 0.2.0')).toBeNull();
		await animationsSettled(document.body);
	}}
>
	<Toaster />
</Story>

<!-- For a look at it, and the check of its colours. -->
<Story
	name="Notice that stays"
	asChild
	beforeEach={() => withdrawOffer}
	play={async () => {
		offerRestart('0.2.0');
		await screen.findByText('Update ready, installs on restart');
		await animationsSettled(document.body);
	}}
>
	<Toaster />
</Story>

<!-- Verifies: FR-LIC-05, UF-15 -->
<Story
	name="What's new"
	asChild
	play={async () => {
		const dialog = within(await screen.findByRole('dialog', { name: "What's new in Chesson" }));
		await animationsSettled(document.body);
		await expect(dialog.getByRole('heading', { name: 'Version 0.1.0' })).toBeVisible();
		await expect(dialog.getAllByRole('listitem').length).toBeGreaterThan(1);
		await userEvent.click(dialog.getByRole('button', { name: 'Continue' }));
		await expect(onclose).toHaveBeenCalledOnce();
	}}
>
	<NewsDialog news={allNews} {onclose} />
</Story>
