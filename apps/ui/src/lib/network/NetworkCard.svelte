<!--
	@component
	The Network page on the Settings screen (FR-DAT-08): the Offline switch, and every host that the app can contact.
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Host } from './network.svelte.ts';

	interface Props {
		offline: boolean;
		hosts: readonly Host[];
		onoffline: (offline: boolean) => void;
	}

	const purposes: Record<Host['purpose'], string> = {
		games: m.network_purpose_games(),
		releases: m.network_purpose_releases(),
		files: m.network_purpose_files()
	};

	let { offline, hosts, onoffline }: Props = $props();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.network_title()}</h2></Card.Title>
		<Card.Description>
			{m.network_about({ app: APP_NAME })}
		</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<ul class="divide-y rounded-sm border" aria-label={m.network_sites({ app: APP_NAME })}>
			{#each hosts as { host, name, purpose } (host)}
				<li class="px-3 py-2 compact:py-1">
					<p class="wrap-anywhere">
						<span class="font-medium">{name}</span>
						<span class="text-muted-foreground">{host}</span>
					</p>
					<p class="text-muted-foreground">{purposes[purpose]}</p>
				</li>
			{/each}
		</ul>
		<SettingSwitch
			name={m.network_offline()}
			help={m.network_offline_help()}
			checked={offline}
			onchange={onoffline}
		/>
	</Card.Content>
</Card.Root>
