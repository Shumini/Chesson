<!--
	@component
	The Network page on the Settings screen (FR-DAT-08): the Offline switch, and every host that the app can contact.
-->
<script lang="ts">
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { formatSource } from '#lib/library/format.ts';
	import type { Host } from './network.svelte.ts';

	interface Props {
		offline: boolean;
		hosts: Host[];
		onoffline: (offline: boolean) => void;
	}

	let { offline, hosts, onoffline }: Props = $props();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>Network</Card.Title>
		<Card.Description>
			Chesson contacts only these sites. It sends no statistics and no reports.
		</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<ul class="divide-y rounded-sm border" aria-label="Sites that Chesson can contact">
			{#each hosts as { host, site, purpose } (host)}
				<li class="px-3 py-2 compact:py-1">
					<p class="wrap-anywhere">
						<span class="font-medium">{formatSource(site)}</span>
						<span class="text-muted-foreground">{host}</span>
					</p>
					<p class="text-muted-foreground">{purpose}</p>
				</li>
			{/each}
		</ul>
		<SettingSwitch
			name="Stay offline"
			help="Nothing is sent. New games wait until you turn this off."
			checked={offline}
			onchange={onoffline}
		/>
	</Card.Content>
</Card.Root>
