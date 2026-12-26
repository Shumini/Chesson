<!-- The index of Settings and the section that is open (FR-APP-09), in windows of several sizes. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import { sections } from '#lib/settings/sections.ts';
	import { animationsSettled } from './helpers.ts';
	import { mockSettings } from './mock-settings.ts';
	import SettingsDemo from './SettingsDemo.svelte';
	import { mod } from '../../.storybook/keys.ts';

	const onpath = fn();

	const size = (name: string, width: number, height: number) => ({
		name,
		styles: { width: `${width}px`, height: `${height}px` }
	});

	const { Story } = defineMeta({
		title: 'Settings/Index and sections',
		component: SettingsDemo,
		args: { onpath },
		parameters: {
			layout: 'fullscreen',
			viewport: {
				options: {
					desktop: size('Smallest desktop window', 960, 640),
					laptop: size('Laptop', 1280, 820),
					narrowest: size('Narrowest window with both', 600, 900),
					narrower: size('One pixel narrower', 599, 900),
					phone: size('Phone', 393, 852)
				}
			}
		},
		// What measures the width never makes the page wider.
		afterEach: () => expect(document.documentElement.scrollWidth).toBe(window.innerWidth),
		beforeEach: () => {
			onpath.mockClear();
			remembered.settingsSection = 'profile';
			return mockSettings();
		}
	});

	const inWindow = (value: string) => ({ viewport: { value } });

	const index = () => screen.queryByRole('navigation', { name: 'Settings' });
	const links = () => within(index()!).getAllByRole('link');
	const link = (name: string) => within(index()!).getByRole('link', { name });
	/** The section with this name, once its cards are there. */
	const opened = async (name: string) => {
		const section = await screen.findByRole('region', { name });
		return { section, heading: (await within(section).findAllByRole('heading', { level: 2 }))[0]! };
	};
	const labels = sections.map(({ label }) => label);

	/** Goes through all sections, and checks what each looks like in the index. */
	async function openEach(choose: (name: string) => Promise<void>) {
		// Ends with the one that was open at first, which has to be chosen too.
		for (const name of [...labels.slice(1), labels[0]!]) {
			await choose(name);
			const { section, heading } = await opened(name);
			await expect(section).toBeVisible();
			await waitFor(() => expect(heading).toHaveFocus());
			await expect(labels.filter((label) => screen.queryByRole('region', { name: label }))).toEqual([name]);
			await expect(onpath).toHaveBeenLastCalledWith(sections.find(({ label }) => label === name)!.href);
			const current = within(index()!).getAllByRole('link', { current: 'page' });
			await expect(current.map((entry) => entry.textContent.trim())).toEqual([name]);
			// Not only another colour (FR-ACC-05).
			await expect(getComputedStyle(current[0]!).fontWeight).toBe('600');
		}
	}
</script>

<!-- Verifies: FR-APP-09, FR-ACC-05 -->
<Story
	name="Beside each other"
	globals={inWindow('desktop')}
	play={async () => {
		// The first time, Settings opens at the profile, and the focus stays where it was.
		const { heading } = await opened('Profile');
		await expect(onpath.mock.calls).toEqual([['/settings/profile']]);
		await expect(heading).not.toHaveFocus();
		await expect(links().map((entry) => entry.textContent.trim())).toEqual(labels);
		await openEach((name) => userEvent.click(link(name)));
		// Choosing the one that is open goes to its heading too.
		await userEvent.click(link('Profile'));
		await waitFor(async () => expect((await opened('Profile')).heading).toHaveFocus());
		// The index stays while the section scrolls.
		const { section } = await opened('Profile');
		const { top } = index()!.getBoundingClientRect();
		await expect(section.scrollHeight).toBeGreaterThan(section.clientHeight);
		section.scrollTo(0, section.scrollHeight);
		await expect(section.scrollTop).toBeGreaterThan(0);
		await expect(index()!.getBoundingClientRect().top).toBe(top);
		// The next one starts at its top.
		await userEvent.click(link('Board and pieces'));
		await expect((await opened('Board and pieces')).section.scrollTop).toBe(0);
	}}
/>

<!-- Verifies: FR-APP-09, NFR-A11Y-02 -->
<Story
	name="With the keyboard"
	globals={inWindow('laptop')}
	play={async () => {
		await opened('Profile');
		await openEach(async (name) => {
			link(name).focus();
			await userEvent.keyboard('{Enter}');
		});
		// From the heading, Tab goes on into the section.
		await userEvent.tab();
		await expect(screen.getByRole('textbox', { name: 'Your name' })).toHaveFocus();
	}}
/>

<!-- Verifies: FR-APP-09, FR-APP-11 -->
<Story
	name="Opens where it was left"
	globals={inWindow('laptop')}
	args={{ start: '/settings/sounds' }}
	play={async () => {
		await opened('Sounds');
		await expect(remembered.settingsSection).toBe('sounds');
		await userEvent.click(within(screen.getByRole('navigation', { name: 'Main' })).getByText('Settings'));
		await opened('Sounds');
		await expect(onpath.mock.calls).toEqual([['/settings'], ['/settings/sounds']]);
	}}
/>

<!-- Verifies: FR-APP-09 -->
<Story
	name="Narrowest window with both"
	globals={inWindow('narrowest')}
	args={{ start: '/settings/board' }}
	play={async () => {
		const { section } = await opened('Board and pieces');
		await waitFor(() => expect(index()).toBeVisible());
		// The section is as wide as on the smallest phone.
		await expect(section.offsetWidth).toBeGreaterThanOrEqual(360);
		await expect(section.scrollWidth).toBe(section.clientWidth);
		await expect(screen.queryByRole('link', { name: 'All settings' })).toBeNull();
	}}
/>

<Story
	name="One pixel narrower"
	globals={inWindow('narrower')}
	args={{ start: '/settings/board' }}
	play={async () => {
		await opened('Board and pieces');
		await expect(index()).toBeNull();
		await expect(screen.getByRole('link', { name: 'All settings' })).toBeVisible();
	}}
/>

<!-- Verifies: FR-APP-09, NFR-A11Y-02 -->
<Story
	name="Phone, the list"
	globals={inWindow('phone')}
	play={async () => {
		await expect(links().map((entry) => entry.textContent.trim())).toEqual(labels);
		await expect(within(index()!).queryByRole('link', { current: 'page' })).toBeNull();
		await expect(onpath).not.toHaveBeenCalled();
		for (const name of labels) {
			await userEvent.click(link(name));
			const { heading } = await opened(name);
			await waitFor(() => expect(heading).toHaveFocus());
			await expect(index()).toBeNull();
			await userEvent.click(screen.getByRole('link', { name: 'All settings' }));
			// Back in the list, the focus is where the player left it.
			await waitFor(() => expect(link(name)).toHaveFocus());
			await expect(screen.queryByRole('region')).toBeNull();
		}
	}}
/>

<Story
	name="Phone, a section"
	globals={inWindow('phone')}
	args={{ start: '/settings/network' }}
	play={async () => void (await opened('Network and background'))}
/>

<!-- The network settings can't be read, so there is no card with a heading. -->
<Story
	name="Section that can't be read"
	globals={inWindow('desktop')}
	beforeEach={() => {
		network.settings = null;
		network.error = 'The library can’t be read.';
	}}
	play={async () => {
		await opened('Profile');
		await userEvent.click(link('Network and background'));
		const section = await screen.findByRole('region', { name: 'Network and background' });
		await waitFor(() => expect(section).toHaveFocus());
		await expect(within(section).getByRole('alert')).toBeVisible();
	}}
/>

<!-- Verifies: FR-APP-04, FR-APP-09 -->
<Story
	name="From the command palette"
	globals={inWindow('laptop')}
	play={async () => {
		await opened('Profile');
		for (const name of [...labels].reverse()) {
			await userEvent.keyboard(mod('k'));
			const palette = within(await screen.findByRole('dialog', { name: 'Commands' }));
			await userEvent.type(palette.getByRole('combobox'), name);
			const option = palette.getByRole('option', { name: `Settings: ${name}` });
			await waitFor(() => expect(option).toBeVisible());
			await userEvent.click(option);
			const { heading } = await opened(name);
			await waitFor(() => expect(heading).toHaveFocus());
			await animationsSettled(document.body);
		}
	}}
/>

<!-- Verifies: FR-APP-05, NFR-A11Y-02 -->
<Story
	name="From the shortcuts sheet"
	globals={inWindow('laptop')}
	play={async () => {
		await opened('Profile');
		// The second time the section is open already.
		for (let times = 0; times < 2; times++) {
			await userEvent.keyboard('?');
			const sheet = within(await screen.findByRole('dialog', { name: 'Keyboard shortcuts' }));
			await userEvent.click(sheet.getByRole('button', { name: 'Change them in Settings' }));
			const { heading } = await opened('Keyboard shortcuts');
			await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
			await waitFor(() => expect(heading).toHaveFocus());
		}
		await expect(onpath).toHaveBeenLastCalledWith('/settings/shortcuts');
	}}
/>
