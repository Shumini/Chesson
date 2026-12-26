<!--
	@component
	Which of the game's reviews is shown, the quick one or the deep one, and the way to a deeper one (FR-REV-10).
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { PassDto as Pass } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import type { Job } from '#lib/jobs/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { deeperStatus, effortName } from './depth.ts';
	import type { Report } from './review.svelte.ts';

	interface Props {
		report: Report;
		/** The job that reviews games in the background. */
		job: Job | undefined;
		onshow: (pass: Pass) => void;
		/** The player wants to choose how deep. */
		ondeeper: () => void;
		oncancel: () => void;
		/** Shows the jobs, where the player can pause this one. */
		onjobs: () => void;
	}

	let { report, job, onshow, ondeeper, oncancel, onjobs }: Props = $props();

	const shown = $derived(report.pass === 'deep' && report.deep ? effortName(report.deep) : m.review_quick());
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<Button variant="outline" size="xs" class="tabular-nums" {...props}>
				<span class="sr-only">{m.common_name_of_setting({ name: m.review_shown() })}</span>
				{report.queuedDeep ? deeperStatus(report.game, job) : shown}
				<ChevronDownIcon data-icon="inline-end" />
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content class="w-auto" align="end">
		<DropdownMenu.RadioGroup bind:value={() => report.pass, (pass) => onshow(pass as Pass)}>
			<DropdownMenu.RadioItem value="quick" closeOnSelect>{m.review_quick()}</DropdownMenu.RadioItem>
			{#if report.deep}
				<DropdownMenu.RadioItem value="deep" closeOnSelect>{effortName(report.deep)}</DropdownMenu.RadioItem>
			{/if}
		</DropdownMenu.RadioGroup>
		<DropdownMenu.Separator />
		{#if report.queuedDeep}
			<DropdownMenu.Item onSelect={onjobs}>{m.jobs_card_show()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={oncancel}>{m.review_deeper_cancel()}</DropdownMenu.Item>
		{:else}
			<!-- The quick review comes first. It takes seconds. -->
			<DropdownMenu.Item disabled={report.status.kind !== 'done'} onSelect={ondeeper}>
				{m.review_deeper()}
			</DropdownMenu.Item>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
