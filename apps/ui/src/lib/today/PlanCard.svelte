<!--
	@component
	The daily plan on the Settings screen: how much time a day, and for how many tasks (FR-TOD-01).
-->
<script lang="ts">
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import { formatTime } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Settings } from './plan-settings.svelte.ts';

	interface Props {
		/** `null` while they are being read. */
		settings: Settings | null;
		error?: string | null;
		onchange: (settings: Settings) => void;
	}

	let { settings, error = null, onchange }: Props = $props();

	const times = [15, 30, 45].map((minutes) => ({ value: String(minutes), label: formatTime(60 * minutes) }));
	const sizes = [2, 3, 4, 5].map((count) => ({
		value: String(count),
		label: m.plan_tasks_count({ count })
	}));
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.plan_title()}</h2></Card.Title>
		<Card.Description>{m.plan_about()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		{#if settings}
			<SettingRows>
				<SettingMenu
					name={m.plan_minutes()}
					help={m.plan_minutes_help()}
					options={times}
					value={String(settings.minutes)}
					onchange={(minutes) => onchange({ ...settings, minutes: Number(minutes) })}
				/>
				<SettingMenu
					name={m.plan_tasks()}
					help={m.plan_tasks_help()}
					options={sizes}
					value={String(settings.tasks)}
					onchange={(tasks) => onchange({ ...settings, tasks: Number(tasks) })}
				/>
			</SettingRows>
		{/if}
	</Card.Content>
</Card.Root>
