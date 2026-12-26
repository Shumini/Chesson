<!--
	@component
	The app itself, on the Settings screen: its versions, its own licence, and the ways to its source code and to the
	licences of everything in it (FR-APP-15).
-->
<script lang="ts">
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { AppInfo } from './about.svelte.ts';

	interface Props {
		/** `null` until it is known. */
		info: AppInfo | null;
		/** The name of the engine with its version. `null` until it is known. */
		engine: string | null;
		error?: string | null;
		onsource: () => void;
		onlicences: () => void;
		onprivacy: () => void;
		onreport: () => void;
	}

	let { info, engine, error = null, onsource, onlicences, onprivacy, onreport }: Props = $props();

	const facts = $derived([
		{ name: m.about_version(), value: info?.version },
		{ name: m.engine_title(), value: engine ?? undefined },
		{ name: m.about_scoring(), value: info && m.about_scoring_version({ version: info.scoringVersion }) }
	]);
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.about_title({ app: APP_NAME })}</h2></Card.Title>
		<Card.Description>{m.about_help({ app: APP_NAME })}</Card.Description>
	</Card.Header>
	<Card.Content>
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		<dl class="grid gap-3 compact:gap-2">
			{#each facts.filter(({ value }) => value) as { name, value } (name)}
				<div>
					<dt class="font-medium">{name}</dt>
					<dd class="text-muted-foreground tabular-nums select-text">{value}</dd>
				</div>
			{/each}
		</dl>
		<div class="flex flex-wrap gap-2">
			<Button variant="outline" onclick={onreport}>{m.report_title()}</Button>
			<Button variant="outline" onclick={onprivacy}>{m.help_privacy()}</Button>
			<Button variant="outline" onclick={onlicences}>{m.about_licences()}</Button>
			<Button variant="outline" onclick={onsource}>
				{m.about_source_code()}
				<ExternalLinkIcon data-icon="inline-end" class="rtl:-scale-x-100" />
			</Button>
		</div>
	</Card.Content>
</Card.Root>
