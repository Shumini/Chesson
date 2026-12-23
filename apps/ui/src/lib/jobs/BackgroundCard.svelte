<!--
	@component
	The work in the background on the Settings screen: the way to the jobs panel, and the notifications (FR-APP-08).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import type { Activity } from './format.ts';

	interface Props {
		activity: Activity | null;
		notifications: boolean;
		onjobs: () => void;
		onnotifications: (wanted: boolean) => void;
	}

	let { activity, notifications, onjobs, onnotifications }: Props = $props();

	const words: Record<Activity, string> = {
		failed: 'A job has failed.',
		running: 'Working on it.',
		paused: 'Paused.'
	};
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>Background work</Card.Title>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
			<div class="mr-auto">
				<p class="font-medium">Imports and new games</p>
				<p class={activity === 'failed' ? 'text-destructive' : 'text-muted-foreground'}>
					{activity ? words[activity] : 'Nothing is running.'}
				</p>
			</div>
			<Button variant="outline" onclick={onjobs}>Show jobs</Button>
		</div>
		<SettingSwitch
			name="Notifications"
			help="Tells you when long work ends while you do something else."
			checked={notifications}
			onchange={onnotifications}
		/>
	</Card.Content>
</Card.Root>
