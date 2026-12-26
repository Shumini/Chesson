<!-- The navigation (FR-APP-01) in the reference windows of the art direction's layout rules, with a board screen in
     it. Each story draws the app in a box of that window's size. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fireEvent, fn, userEvent, waitFor, within } from 'storybook/test';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import type { Activity } from '#lib/jobs/format.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import AppShell from '#lib/shell/AppShell.svelte';
	import { limitContextMenu } from '#lib/shell/context-menu.ts';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import type { NavigationForm } from '#lib/shell/navigation.ts';
	import { START } from './chessboard-positions.ts';

	interface Window {
		width: number;
		height: number;
		path?: string;
		activity?: Activity;
		percentDone?: number;
		offline?: boolean;
	}

	const onjobs = fn();

	const { Story } = defineMeta({
		title: 'Layout/App shell',
		parameters: { layout: 'fullscreen' }
	});

	/** Checks the form of the navigation, its links, and the board beside it. */
	async function expectShell(canvasElement: HTMLElement, form: NavigationForm, board: number) {
		await waitFor(() => expect(canvasElement.querySelectorAll('cg-board piece')).toHaveLength(32));
		const nav = within(canvasElement).getByRole('navigation', { name: 'Main' });
		await waitFor(() => expect(nav).toHaveAttribute('data-form', form));
		if (form !== 'bar') await expect(nav.offsetWidth).toBe(form === 'rail' ? 64 : 224);
		const links = within(nav).getAllByRole('link');
		await expect(links.map((link) => link.textContent.trim())).toEqual([
			'Today',
			'History',
			'Review',
			'Train',
			'Analyze',
			'Settings'
		]);
		await expect(within(nav).getByRole('link', { current: 'page' })).toHaveTextContent('Analyze');
		const width = () =>
			canvasElement.querySelector('[data-slot="board-screen-board"]')!.getBoundingClientRect().width;
		await waitFor(() => expect(width()).toBe(board));
		const app = canvasElement.querySelector('[data-slot="app-shell"]')!;
		// Nothing is cut off, and the labels fit.
		await expect(app.scrollWidth).toBe(app.clientWidth);
		for (const link of links) await expect(link.scrollWidth).toBeLessThanOrEqual(link.clientWidth);
	}
</script>

{#snippet withStrip(args: Window)}
	{#snippet strip()}<p class="bg-sidebar p-4">Strip</p>{/snippet}
	<div style:width="{args.width}px" style:height="{args.height}px" class="bg-background">
		<AppShell path="/train" {strip}><div class="size-full">Screen</div></AppShell>
	</div>
{/snippet}

{#snippet app(args: Window)}
	<div style:width="{args.width}px" style:height="{args.height}px" class="bg-background">
		<AppShell
			path={args.path ?? '/analyze'}
			activity={args.activity}
			percentDone={args.percentDone}
			offline={args.offline}
			{onjobs}
		>
			<BoardScreen panelLabel="Game">
				{#snippet board()}
					<Chessboard fen={START.fen} viewOnly />
				{/snippet}
				{#snippet panel()}
					<Card.Root size="sm" class="flex-1">
						<Card.Header><Card.Title>Analysis board</Card.Title></Card.Header>
					</Card.Root>
				{/snippet}
			</BoardScreen>
		</AppShell>
	</div>
{/snippet}

<!-- Verifies: FR-APP-01 -->
<Story
	name="Rail, smallest desktop window"
	args={{ width: 960, height: 640 } as Window}
	template={app}
	play={({ canvasElement }) => expectShell(canvasElement, 'rail', 504)}
/>

<!-- Verifies: FR-APP-01 -->
<Story
	name="Rail, 1280 by 820"
	args={{ width: 1280, height: 820 } as Window}
	template={app}
	play={({ canvasElement }) => expectShell(canvasElement, 'rail', 768)}
/>

<!-- Verifies: FR-APP-01 -->
<Story
	name="Sidebar, 1920 by 1000"
	args={{ width: 1920, height: 1000 } as Window}
	template={app}
	play={({ canvasElement }) => expectShell(canvasElement, 'sidebar', 952)}
/>

<!-- The sidebar would make the board smaller once the player widens the panel. -->
<!-- Verifies: FR-APP-01, FR-APP-11 -->
<Story
	name="Sidebar or rail, 1470 by 860"
	args={{ width: 1470, height: 860 } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		await expectShell(canvasElement, 'sidebar', 808);
		remembered.panel = 560;
		await expectShell(canvasElement, 'rail', 768);
	}}
/>

<!-- Verifies: FR-APP-01 -->
<Story
	name="Bottom bar, phone"
	args={{ width: 393, height: 852 } as Window}
	template={app}
	play={({ canvasElement }) => expectShell(canvasElement, 'bar', 360)}
/>

<!-- Verifies: FR-APP-01 -->
<Story
	name="Rail, phone held sideways"
	args={{ width: 852, height: 393 } as Window}
	template={app}
	play={({ canvasElement }) => expectShell(canvasElement, 'rail', 360)}
/>

<!-- While the player is at a task of the day. Verifies: UF-04 -->
<Story
	name="A strip in the place of the navigation"
	args={{ width: 393, height: 852 } as Window}
	template={withStrip}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(canvas.queryByRole('navigation')).toBeNull();
		const strip = canvas.getByText('Strip').getBoundingClientRect();
		const screen = canvas.getByText('Screen').getBoundingClientRect();
		await expect([strip.width, screen.width]).toEqual([393, 393]);
		await expect(screen.top).toBe(strip.bottom);
		await expect(screen.height).toBe(852 - strip.height);
	}}
/>

<!-- Verifies: NFR-A11Y-05 -->
<Story
	name="Bottom bar, text at 200%"
	args={{ width: 393, height: 852 } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		document.documentElement.style.fontSize = '200%';
		try {
			const nav = within(canvasElement).getByRole('navigation', { name: 'Main' });
			const links = within(nav).getAllByRole('link');
			await expect(links).toHaveLength(6);
			// All six fit, and their labels are 1.3 times as big as normal.
			for (const link of links) {
				await expect(getComputedStyle(link).fontSize).toBe('15.6px');
				await expect(link.scrollWidth).toBeLessThanOrEqual(link.clientWidth);
			}
			await expect(nav.scrollWidth).toBe(393);
		} finally {
			document.documentElement.style.fontSize = '';
		}
	}}
/>

<!-- Verifies: NFR-A11Y-05, FR-ACC-06 -->
<Story
	name="Label held down, text at 200%"
	args={{ width: 393, height: 852 } as Window}
	template={app}
	parameters={{ textSize: 200 }}
	play={async ({ canvasElement }) => {
		const link = within(canvasElement).getByRole('link', { name: 'Train' });
		const large = () => canvasElement.querySelector('[data-slot="app-shell-held"]');
		await fireEvent.pointerDown(link);
		await waitFor(() => expect(large()).toHaveTextContent('Train'), { timeout: 2000 });
		await expect(getComputedStyle(large()!.firstElementChild!).fontSize).toBe('64px');
		await fireEvent.pointerUp(link);
		await waitFor(() => expect(large()).toBeNull());
		// A short press only follows the link.
		await fireEvent.pointerDown(link);
		await fireEvent.pointerUp(link);
		await new Promise((done) => setTimeout(done, 700));
		await expect(large()).toBeNull();
		// Nor does the right mouse button show it, whose menu can take the event for its release.
		await fireEvent.pointerDown(link, { button: 2 });
		await new Promise((done) => setTimeout(done, 700));
		await expect(large()).toBeNull();
		// The menu of a long press on Android doesn't get in the way.
		await fireEvent.pointerDown(link);
		await expect(await fireEvent.contextMenu(link)).toBe(false);
		await waitFor(() => expect(large()).not.toBeNull(), { timeout: 2000 });
	}}
/>

<!-- Verifies: NFR-A11Y-05 -->
<Story
	name="Jobs held down, text at 200%"
	args={{ width: 960, height: 640, activity: 'paused' } as Window}
	template={app}
	parameters={{ textSize: 200 }}
	play={async ({ canvasElement }) => {
		const button = within(canvasElement).getByRole('button', { name: 'Jobs (jobs are paused)' });
		const large = () => canvasElement.querySelector('[data-slot="app-shell-held"]');
		await fireEvent.pointerDown(button);
		await waitFor(() => expect(large()).toHaveTextContent('Jobs'), { timeout: 2000 });
	}}
/>

<!-- Verifies: FR-APP-06 -->
<Story name="Screen without content">
	{#snippet template()}
		<div class="h-screen bg-background">
			<AppShell path="/history">
				<EmptyScreen title="History" text="Your games will be here once you import them." />
			</AppShell>
		</div>
	{/snippet}
</Story>

<!-- Verifies: FR-APP-07 -->
<Story
	name="Rail, jobs running while offline"
	args={{ width: 960, height: 640, activity: 'running', offline: true } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		const nav = within(canvasElement).getByRole('navigation', { name: 'Main' });
		const offline = within(nav).getByRole('link', { name: 'Offline' });
		await expect(offline).toBeVisible();
		// Straight to the switch.
		await expect(offline).toHaveAttribute('href', '/settings/network');
		await userEvent.click(within(nav).getByRole('button', { name: 'Jobs (jobs are running)' }));
		await expect(onjobs).toHaveBeenCalled();
	}}
/>

<!-- Verifies: FR-APP-07 -->
<Story
	name="Sidebar, jobs 65% done"
	args={{ width: 1920, height: 1000, activity: 'running', percentDone: 65 } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		const jobs = within(canvasElement).getByRole('button', { name: 'Jobs (jobs are running)' });
		await expect(jobs.querySelector('circle:last-child')).toHaveAttribute('stroke-dasharray', '65 100');
		// Something that moves all the time has the page drawn all the time.
		await expect(jobs.getAnimations({ subtree: true })).toEqual([]);
	}}
/>

<Story
	name="Sidebar, a job has failed"
	args={{ width: 1920, height: 1000, activity: 'failed' } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		await expect(
			within(canvasElement).getByRole('button', { name: 'Jobs (a job has failed)' })
		).toBeVisible();
	}}
/>

<Story
	name="Bottom bar, a job has failed"
	args={{ width: 393, height: 852, activity: 'failed' } as Window}
	template={app}
	play={async ({ canvasElement }) => {
		const settings = within(canvasElement).getByRole('link', { name: 'Settings (a job has failed)' });
		await expect(settings.querySelector('[data-slot="app-shell-dot"]')).toBeVisible();
	}}
/>

<Story
	name="Right click"
	play={async ({ canvasElement }) => {
		const undo = limitContextMenu();
		const view = within(canvasElement);
		/** Whether the browser may show its menu in the middle of this element. */
		const shows = (element: Element) => {
			const box = element.getBoundingClientRect();
			const [clientX, clientY] = [box.x + box.width / 2, box.y + box.height / 2];
			return fireEvent.contextMenu(element, { clientX, clientY });
		};
		try {
			const text = view.getByText('1. e4 e5');
			await expect(shows(view.getByRole('textbox'))).toBe(true);
			await expect(shows(text)).toBe(false);
			getSelection()!.selectAllChildren(text);
			await expect(shows(text)).toBe(true);
			await expect(shows(view.getByText('Not selected'))).toBe(false);
		} finally {
			getSelection()!.removeAllRanges();
			undo();
		}
	}}
>
	<div class="grid justify-items-start gap-4 p-4">
		<p>1. e4 e5</p>
		<p>Not selected</p>
		<Input aria-label="Name" />
	</div>
</Story>
