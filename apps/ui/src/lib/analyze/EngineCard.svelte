<!--
	@component
	The engine on the Settings screen (FR-APP-09): how many processor threads and how much memory it may use.
-->
<script lang="ts">
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { EngineSettings } from './analyze.svelte.ts';

	interface Props {
		/** `null` until they are read. */
		settings: EngineSettings | null;
		error?: string | null;
		/** `null` leaves the choice to the app. */
		onchange: (threads: number | null, hashMb: number | null) => void;
	}

	let { settings, error = null, onchange }: Props = $props();

	const AUTOMATIC = 'automatic';
	const toValue = (choice: number | null) => (choice === null ? AUTOMATIC : String(choice));
	const toChoice = (value: string) => (value === AUTOMATIC ? null : Number(value));

	const options = (choices: number[], automatic: string, label: (choice: number) => string) => [
		{ value: AUTOMATIC, label: m.engine_automatic({ value: automatic }) },
		...choices.map((choice) => ({ value: String(choice), label: label(choice) }))
	];
	const megabytes = (size: number) => m.engine_megabytes({ size });
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{m.engine_title()}</Card.Title>
		<Card.Description>{m.engine_help()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if settings}
			{@const { threads, hashMb } = settings}
			<SettingMenu
				name={m.engine_threads()}
				help={m.engine_threads_help()}
				options={options(
					Array.from({ length: settings.maxThreads }, (_, i) => i + 1),
					String(settings.automaticThreads),
					String
				)}
				value={toValue(threads)}
				onchange={(value) => onchange(toChoice(value), hashMb)}
			/>
			<SettingMenu
				name={m.engine_hash()}
				help={m.engine_hash_help()}
				options={options(settings.hashSizesMb, megabytes(settings.automaticHashMb), megabytes)}
				value={toValue(hashMb)}
				onchange={(value) => onchange(threads, toChoice(value))}
			/>
		{/if}
	</Card.Content>
</Card.Root>
