<!--
	@component
	Updates on the Settings screen (FR-LIC-05, FR-LIC-06): how far the next one is, whether they come by themselves, and
	from which channel.
-->
<script lang="ts">
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import Segments from '#lib/design/Segments.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { formatMoment } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { UpdateChannel, UpdateState } from './updates.svelte.ts';

	interface Props {
		state: UpdateState;
		/** The version that runs. `undefined` until it is known. */
		version: string | undefined;
		error?: string | null;
		isRestarting?: boolean;
		onlook: () => void;
		ondownload: () => void;
		onrestart: () => void;
		onautomatic: (automatic: boolean) => void;
		onchannel: (channel: UpdateChannel) => void;
		onpage: () => void;
		onnews: () => void;
	}

	let {
		state,
		version,
		error = null,
		isRestarting = false,
		onlook,
		ondownload,
		onrestart,
		onautomatic,
		onchannel,
		onpage,
		onnews
	}: Props = $props();

	const stage = $derived(state.stage);
	const isBusy = $derived(stage.kind === 'looking' || stage.kind === 'downloading');
	/** The one that didn't work, unless another try is under way. */
	const failed = $derived(isBusy || stage.kind === 'ready' ? null : state.failed);

	const channels: { value: UpdateChannel; label: string }[] = [
		{ value: 'stable', label: m.updates_channel_stable() },
		{ value: 'beta', label: m.updates_channel_beta() }
	];

	const status = $derived.by(() => {
		if (failed !== null) return m.updates_not_installed({ app: APP_NAME, version: failed });
		if (stage.kind === 'looking') return m.updates_looking();
		if (stage.kind === 'available') return m.updates_available({ app: APP_NAME, version: stage.version });
		if (stage.kind === 'downloading')
			return m.updates_downloading({ app: APP_NAME, version: stage.version, percent: stage.percent });
		if (stage.kind === 'ready') {
			const text = state.needsPermission ? m.updates_ready_with_password : m.updates_ready;
			return text({ app: APP_NAME, version: stage.version });
		}
		if (version === undefined) return '';
		const isNewest = state.lookedAt !== null && state.problem === null;
		return (isNewest ? m.updates_none : m.updates_not_looked)({ app: APP_NAME, version });
	});
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.updates_title()}</h2></Card.Title>
		<Card.Description>{m.updates_about({ app: APP_NAME })}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if !state.isPossible}
			<p>{m.updates_not_here({ app: APP_NAME })}</p>
		{:else}
			<div>
				<p class="font-medium tabular-nums" role="status">{status}</p>
				{#if state.lookedAt !== null}
					<p class="text-muted-foreground tabular-nums">
						{m.updates_looked({ date: formatMoment(state.lookedAt) })}
					</p>
				{/if}
				{#if state.problem !== null && !isBusy}
					<p class="text-destructive" role="alert">{state.problem}</p>
				{/if}
				{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
			</div>
		{/if}
		<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
			{#if state.isPossible}
				{#if stage.kind === 'ready'}
					<Button disabled={isRestarting} onclick={onrestart}>{m.updates_restart()}</Button>
				{:else if stage.kind === 'available' || failed !== null}
					<Button onclick={ondownload}>{m.updates_download()}</Button>
				{:else}
					<Button variant="outline" disabled={isBusy} onclick={onlook}>{m.updates_look()}</Button>
				{/if}
			{/if}
			{#if !state.isPossible || failed !== null}
				<Button variant="outline" onclick={onpage}>
					{m.updates_download_yourself()}
					<ExternalLinkIcon data-icon="inline-end" class="rtl:-scale-x-100" />
				</Button>
			{/if}
			<Button variant="outline" onclick={onnews}>{m.updates_news()}</Button>
		</div>
		{#if state.isPossible}
			<SettingRows>
				<SettingSwitch
					name={m.updates_automatic()}
					help={m.updates_automatic_help({ app: APP_NAME })}
					checked={state.automatic}
					onchange={onautomatic}
				/>
				<Segments
					label={m.updates_channel()}
					help={m.updates_channel_help()}
					options={channels}
					bind:value={() => state.channel, onchannel}
				/>
			</SettingRows>
		{/if}
	</Card.Content>
</Card.Root>
