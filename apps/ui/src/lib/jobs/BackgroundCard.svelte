<!--
	@component
	The work in the background on the Settings screen: the way to the jobs panel, and the notifications (FR-APP-08).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Activity } from './format.ts';

	interface Props {
		activity: Activity | null;
		notifications: boolean;
		/** How many of the newest games are reviewed without being asked for. */
		automaticReviews: number;
		onjobs: () => void;
		onautomaticreviews: (games: number) => void;
		onnotifications: (wanted: boolean) => void;
	}

	let { activity, notifications, automaticReviews, onjobs, onautomaticreviews, onnotifications }: Props =
		$props();

	const words: Record<Activity, string> = {
		failed: m.jobs_card_failed(),
		running: m.jobs_card_running(),
		paused: m.jobs_card_paused()
	};

	const reviews = [0, 10, 20, 50, 100].map((count) => ({
		value: String(count),
		label: count === 0 ? m.review_automatic_none() : m.review_automatic_games({ count })
	}));
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.jobs_card_title()}</h2></Card.Title>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<SettingRows>
			<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
				<div class="me-auto">
					<p class="font-medium">{m.jobs_card_work()}</p>
					<p class={activity === 'failed' ? 'text-destructive' : 'text-muted-foreground'}>
						{activity ? words[activity] : m.jobs_card_none()}
					</p>
				</div>
				<Button variant="outline" onclick={onjobs}>{m.jobs_card_show()}</Button>
			</div>
			<SettingMenu
				name={m.review_automatic()}
				help={m.review_automatic_help()}
				options={reviews}
				value={String(automaticReviews)}
				onchange={(games) => onautomaticreviews(Number(games))}
			/>
			<SettingSwitch
				name={m.jobs_notifications()}
				help={m.jobs_notifications_help()}
				checked={notifications}
				onchange={onnotifications}
			/>
		</SettingRows>
	</Card.Content>
</Card.Root>
