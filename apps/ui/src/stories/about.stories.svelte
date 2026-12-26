<!-- About Chesson, on the Settings screen, and the window with the licences of everything in the app. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import AboutCard from '#lib/about/AboutCard.svelte';
	import LicencesDialog from '#lib/about/LicencesDialog.svelte';
	import { animationsSettled } from './helpers.ts';
	import { LICENCES } from './licences.ts';

	const onsource = fn();
	const onlicences = fn();
	const onprivacy = fn();
	const onreport = fn();

	const { Story } = defineMeta({
		title: 'Settings/About Chesson',
		component: AboutCard,
		args: {
			info: { version: '0.1.0', scoringVersion: 2 },
			engine: 'Stockfish 19',
			onsource,
			onlicences,
			onprivacy,
			onreport
		}
	});

	/** The window, once it has faded in: until then nothing in it counts as visible. */
	const dialog = async () => {
		const window = await screen.findByRole('dialog', { name: 'Licences' });
		await animationsSettled(document.body);
		return within(window);
	};
	const names = () =>
		Array.from(document.querySelectorAll('summary [dir]:first-child'), (name) => name.textContent);
</script>

<!-- Verifies: FR-APP-15, NFR-LEG-01 -->
<Story
	name="Versions"
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		for (const text of ['0.1.0', 'Stockfish 19', 'Version 2']) {
			await expect(canvas.getByText(text)).toBeVisible();
		}
		await userEvent.click(canvas.getByRole('button', { name: 'Source code' }));
		await expect(onsource).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Licences' }));
		await expect(onlicences).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Privacy' }));
		await expect(onprivacy).toHaveBeenCalledOnce();
		await userEvent.click(canvas.getByRole('button', { name: 'Report a problem' }));
		await expect(onreport).toHaveBeenCalledOnce();
	}}
/>

<Story name="Asking the engine" args={{ engine: null }} />

<Story
	name="Engine not started"
	args={{ engine: null, error: 'The engine could not be started: No such file or directory' }}
/>

<!-- Verifies: FR-APP-15, NFR-A11Y-02 -->
<Story
	name="Licences"
	asChild
	play={async () => {
		const window = await dialog();
		const all = [...LICENCES.parts, ...LICENCES.packages];
		await expect(names()).toEqual(all.map(({ name }) => name));
		// The first Tab stop is the field, and each licence opens with a key.
		const field = window.getByRole('searchbox', { name: 'Find by name, licence or author' });
		await waitFor(() => expect(field).toHaveFocus());
		await userEvent.keyboard('tolnay mit');
		await waitFor(() => expect(names()).toEqual(['unicode-ident']));
		await expect(window.getByRole('status')).toHaveTextContent('1 licence');
		await userEvent.tab();
		const entry = document.querySelector('summary')!;
		await expect(entry).toHaveFocus();
		// The browser opens it with Enter or Space, but not for keys of a test.
		await userEvent.click(entry);
		// It has two texts, and both are there.
		await expect(await window.findByText(/^MIT License/)).toBeVisible();
		await expect(window.getByText(/^UNICODE LICENSE V3/)).toBeVisible();
		await expect(window.getByText('https://github.com/dtolnay/unicode-ident')).toBeVisible();
		await userEvent.clear(field);
		await waitFor(() => expect(names()).toHaveLength(all.length));
		await expect(window.getByRole('status')).toHaveTextContent('6 licences');
		await animationsSettled(document.body);
	}}
>
	<LicencesDialog open licences={LICENCES} />
</Story>

<Story
	name="No licence found"
	asChild
	play={async () => {
		const window = await dialog();
		await userEvent.type(window.getByRole('searchbox'), 'zzz');
		await waitFor(() => expect(window.getByRole('status')).toHaveTextContent('0 licences'));
	}}
>
	<LicencesDialog open licences={LICENCES} />
</Story>

<Story name="Reading the licences" asChild><LicencesDialog open licences={null} /></Story>

<Story name="Licences not read" asChild>
	<LicencesDialog
		open
		licences={null}
		error="The licences could not be read: No such file or directory (os error 2)"
	/>
</Story>
