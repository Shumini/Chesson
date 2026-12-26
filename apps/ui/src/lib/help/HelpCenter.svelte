<!--
	@component
	The help and the report of a problem, from every screen. Sits once in the root layout, also while the library can't be
	opened.
-->
<script lang="ts">
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { network } from '#lib/network/network.svelte.ts';
	import HelpDialog from './HelpDialog.svelte';
	import { help, report } from './help.svelte.ts';
	import ReportDialog from './ReportDialog.svelte';
	import { topicOf } from './topics.ts';

	interface Props {
		/** The path of the screen that is open. */
		path: string;
	}

	let { path }: Props = $props();

	offerActions({
		'show-help': { run: () => help.show(topicOf(path)) },
		'show-privacy': { run: () => help.show('privacy') },
		'report-problem': { run: () => void report.open() }
	});
</script>

<HelpDialog
	topic={help.topic}
	hosts={network.settings?.hosts ?? []}
	ontopic={help.show}
	onreport={() => {
		help.close();
		void report.open();
	}}
	onclose={help.close}
/>
<ReportDialog
	open={report.isOpen}
	parts={report.parts}
	error={report.error}
	isSaving={report.isSaving}
	isSaved={report.isSaved}
	onsave={report.save}
	onwrite={report.write}
	onclose={report.close}
/>
