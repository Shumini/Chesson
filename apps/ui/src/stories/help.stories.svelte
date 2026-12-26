<!-- The help, and the report of a problem. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import HelpDialog from '#lib/help/HelpDialog.svelte';
	import ReportDialog from '#lib/help/ReportDialog.svelte';
	import type { TopicId } from '#lib/help/topics.ts';
	import { LABELS } from '#lib/review/labels.ts';
	import { HELP, REPORT } from './help.ts';
	import { animationsSettled } from './helpers.ts';
	import { HOSTS } from './mock-settings.ts';

	const onsave = fn();
	const onwrite = fn();
	const onclose = fn();
	const events = { onsave, onwrite, onclose };

	const { Story } = defineMeta({
		title: 'Help/Windows',
		parameters: { layout: 'fullscreen' },
		beforeEach: () => {
			for (const event of [...Object.values(events), HELP.onreport]) event.mockClear();
		}
	});

	const dialog = async (name: string) => within(await screen.findByRole('dialog', { name }));
	const settled = () => animationsSettled(document.body);

	let topic = $state<TopicId>('review');
</script>

<!-- Verifies: NFR-USE-08, NFR-A11Y-02 -->
<Story
	name="Pages"
	play={async () => {
		topic = 'review';
		const help = await dialog('Help');
		await waitFor(() => expect(help.getByRole('heading', { level: 3, name: 'Review' })).toHaveFocus());
		// The way from the seals of a review to what they mean.
		await userEvent.click(help.getAllByRole('button', { name: 'How moves are judged' })[0]!);
		const heading = await help.findByRole('heading', { level: 3, name: 'How moves are judged' });
		await waitFor(() => expect(heading).toHaveFocus());
		const terms = help.getAllByRole('term').map((term) => term.textContent);
		await expect(terms).toEqual(Object.values(LABELS));
		await expect(help.getByRole('button', { current: 'page' })).toHaveTextContent('How moves are judged');
		await userEvent.click(help.getByRole('button', { name: 'Report a problem' }));
		await expect(HELP.onreport).toHaveBeenCalledOnce();
		await settled();
	}}
>
	<HelpDialog {...HELP} {topic} ontopic={(id) => (topic = id)} />
</Story>

<!-- Verifies: NFR-PRIV-03 -->
<Story
	name="Privacy"
	play={async () => {
		const help = await dialog('Help');
		const terms = help.getAllByRole('term').map((term) => term.textContent);
		await expect(terms).toEqual(HOSTS.map(({ name, host }) => `${name} ${host}`));
		await settled();
	}}
>
	<HelpDialog {...HELP} topic="privacy" />
</Story>

<Story name="Settings" play={settled}><HelpDialog {...HELP} topic="settings" /></Story>

<!-- Verifies: FR-APP-13 -->
<Story
	name="Report"
	play={async () => {
		const report = await dialog('Report a problem');
		// Until the window has faded in, nothing in it counts as visible.
		await settled();
		const parts = within(report.getByRole('list', { name: 'What is in the report' }));
		await expect(parts.getAllByRole('listitem')).toHaveLength(REPORT.length);
		for (const { name, text } of REPORT) {
			await userEvent.click(parts.getByText(name).closest('summary')!);
			await expect(parts.getByText(text.split('\n')[0]!, { exact: false })).toBeVisible();
		}
		await userEvent.click(report.getByRole('button', { name: 'Save report…' }));
		await expect(onsave).toHaveBeenCalledOnce();
		await userEvent.click(report.getByRole('button', { name: 'Write on GitHub' }));
		await expect(onwrite).toHaveBeenCalledOnce();
		// Closing it does neither.
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(onclose).toHaveBeenCalledOnce());
		await expect(onsave).toHaveBeenCalledOnce();
		await settled();
	}}
>
	<ReportDialog open parts={REPORT} {...events} />
</Story>

<Story name="Report saved" play={settled}>
	<ReportDialog open parts={REPORT} isSaved {...events} />
</Story>

<Story name="Putting the report together">
	<ReportDialog open parts={null} {...events} />
</Story>

<Story name="Report not saved" play={settled}>
	<ReportDialog
		open
		parts={REPORT}
		error="The report could not be saved: No space left on device"
		{...events}
	/>
</Story>
