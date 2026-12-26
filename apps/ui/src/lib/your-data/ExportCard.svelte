<!--
	@component
	Takes the data out of Chesson, on the Settings screen: the games, statistics or everything (FR-DAT-05).
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ExportKind } from './your-data.svelte.ts';

	interface Props {
		/** What is being saved. */
		exporting?: ExportKind | null;
		error?: string | null;
		onexport: (what: ExportKind) => void;
	}

	let { exporting = null, error = null, onexport }: Props = $props();

	const kinds: { what: ExportKind; name: string; about: string }[] = [
		{ what: 'games', name: m.export_games(), about: m.export_games_about() },
		{ what: 'gameStatistics', name: m.export_game_statistics(), about: m.export_game_statistics_about() },
		{
			what: 'puzzleStatistics',
			name: m.export_puzzle_statistics(),
			about: m.export_puzzle_statistics_about()
		},
		{ what: 'everything', name: m.export_everything(), about: m.export_everything_about() }
	];
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.export_title()}</h2></Card.Title>
		<Card.Description>{m.export_about({ app: APP_NAME })}</Card.Description>
	</Card.Header>
	<Card.Content>
		<ul class="divide-y rounded-sm border">
			{#each kinds as { what, name, about } (what)}
				<li class="flex flex-wrap items-center justify-end gap-2 px-3 py-2 compact:py-1">
					<div class="min-w-0 flex-1 basis-1/2">
						<p class="font-medium">{name}</p>
						<p class="text-muted-foreground">{about}</p>
					</div>
					<Button
						variant="outline"
						size="xs"
						aria-label={exporting === what ? undefined : m.export_save_what({ what: name })}
						disabled={exporting !== null}
						onclick={() => onexport(what)}
					>
						{exporting === what ? m.export_saving() : m.export_save()}
					</Button>
				</li>
			{/each}
		</ul>
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
	</Card.Content>
</Card.Root>
