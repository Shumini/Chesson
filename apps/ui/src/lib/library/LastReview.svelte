<!--
	@component
	The way back to the game that was reviewed last, above the list of games (FR-REV-25).
-->
<script lang="ts">
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { RESULTS, formatDate, formatPlayers } from './format.ts';
	import type { Game } from './games.svelte.ts';

	interface Props {
		game: Game;
		/** Goes back to its review. */
		onback: () => void;
	}

	let { game, onback }: Props = $props();

	const players = $derived(formatPlayers(game));
	const about = $derived(
		joined([RESULTS[game.result] ?? '', game.playedOn ? formatDate(game.playedOn) : ''].filter(Boolean))
	);
</script>

<section
	aria-labelledby="last-review"
	data-slot="last-review"
	class="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-lg bg-card px-3 py-2 text-card-foreground shadow-1"
>
	<ClipboardListIcon class="size-5 shrink-0 text-tab-review" aria-hidden="true" />
	<div class="min-w-32 flex-1">
		<h2 id="last-review" class="text-sm text-muted-foreground">{m.review_last()}</h2>
		<p class="flex flex-wrap gap-x-2">
			<span dir="auto" class="truncate font-semibold" title={players}>{players}</span>
			<span class="text-muted-foreground tabular-nums">{about}</span>
		</p>
	</div>
	<Button variant="outline" onclick={onback}>{m.review_continue()}</Button>
</section>
