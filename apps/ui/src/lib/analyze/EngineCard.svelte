<!--
	@component
	The engine on the Settings screen (FR-APP-09): how many processor threads and how much memory it may
	use, and how long it thinks about a position.
-->
<script lang="ts">
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import { formatTime } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { EngineChoice, EngineSettings } from './analyze.svelte.ts';

	interface Props {
		/** `null` until they are read. */
		settings: EngineSettings | null;
		error?: string | null;
		onchange: (choice: EngineChoice) => void;
	}

	let { settings, error = null, onchange }: Props = $props();

	/** The first choice of each setting: up to the app, or no limit. */
	const NONE = 'none';
	const toValue = (choice: number | null) => (choice === null ? NONE : String(choice));
	const toChoice = (value: string) => (value === NONE ? null : Number(value));

	const options = (choices: number[], none: string, label: (choice: number) => string) => [
		{ value: NONE, label: none },
		...choices.map((choice) => ({ value: String(choice), label: label(choice) }))
	];
	const megabytes = (size: number) => m.engine_megabytes({ size });
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.engine_title()}</h2></Card.Title>
		<Card.Description>{m.engine_help()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if settings}
			{@const { threads, hashMb, timeLimitSeconds } = settings}
			{@const choice = { threads, hashMb, timeLimitSeconds }}
			<SettingRows>
				<SettingMenu
					name={m.engine_threads()}
					help={m.engine_threads_help()}
					options={options(
						Array.from({ length: settings.maxThreads }, (_, i) => i + 1),
						m.engine_automatic({ value: String(settings.automaticThreads) }),
						String
					)}
					value={toValue(threads)}
					onchange={(value) => onchange({ ...choice, threads: toChoice(value) })}
				/>
				<SettingMenu
					name={m.engine_hash()}
					help={m.engine_hash_help()}
					options={options(
						settings.hashSizesMb,
						m.engine_automatic({ value: megabytes(settings.automaticHashMb) }),
						megabytes
					)}
					value={toValue(hashMb)}
					onchange={(value) => onchange({ ...choice, hashMb: toChoice(value) })}
				/>
				<SettingMenu
					name={m.engine_time_limit()}
					help={m.engine_time_limit_help()}
					options={options(settings.timeLimitsSeconds, m.engine_no_time_limit(), formatTime)}
					value={toValue(timeLimitSeconds)}
					onchange={(value) => onchange({ ...choice, timeLimitSeconds: toChoice(value) })}
				/>
			</SettingRows>
		{/if}
	</Card.Content>
</Card.Root>
