<!--
	@component
	The newest games, in the colour of how they ended, for a screen that has nothing to show without one. Before there
	are any, it offers the import (FR-APP-06).
-->
<script lang="ts">
	import { DEFAULT_PALETTE, DEFAULT_PIECE_SET, pieceImage } from '#lib/board/theme.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { OUTCOMES, RESULTS, formatDate, outcomeFor } from './format.ts';
	import type { Game } from './games.svelte.ts';

	interface Props {
		/** `null` until they are read. */
		games: Game[] | null;
		/** Why they can't be read. */
		error?: string | null;
		onopen: (game: Game) => void;
		onimport: () => void;
		onretry: () => void;
	}

	let { games, error = null, onopen, onimport, onretry }: Props = $props();

	const nameOf = (name: string) => (name === '?' ? m.games_unknown_player() : name);
</script>

{#if error !== null}
	<div class="flex flex-col items-start gap-3">
		<p class="text-destructive" role="alert">{error}</p>
		<Button variant="outline" onclick={onretry}>{m.games_try_again()}</Button>
	</div>
{:else if games?.length === 0}
	<div class="flex flex-col items-start gap-3">
		<p>{m.analysis_no_games()}</p>
		<Button variant="outline" onclick={onimport}>{m.games_import()}</Button>
	</div>
{:else if games}
	<section class="flex flex-col gap-1" aria-labelledby="latest-games">
		<div class="flex flex-wrap items-center justify-between gap-x-2">
			<h2 id="latest-games" class="font-semibold">{m.analysis_your_games()}</h2>
			<Button variant="link" class="min-h-7 px-0" href="/review">{m.analysis_all_games()}</Button>
		</div>
		<ul class="flex flex-col gap-2">
			{#each games as game (game.id)}
				{@const outcome = outcomeFor(game.mySide, game.result)}
				{@const players = m.games_players({ white: nameOf(game.white), black: nameOf(game.black) })}
				{@const side = game.mySide === 'black' ? 'b' : 'w'}
				<li>
					<button
						type="button"
						data-slot="latest-game"
						data-outcome={outcome ?? 'none'}
						class="flex min-h-12 w-full items-center gap-2 rounded-md px-3 pb-1 text-start outline-none"
						title={players}
						onclick={() => onopen(game)}
					>
						<!-- The colour that the player had. -->
						{#if game.mySide}
							<img
								src={pieceImage(DEFAULT_PIECE_SET, DEFAULT_PALETTE, side, 'k')}
								alt={side === 'w' ? m.games_white() : m.games_black()}
								class={['size-7 shrink-0 rounded-sm', side === 'w' ? 'bg-board-dark' : 'bg-board-light']}
								draggable="false"
							/>
						{/if}
						<span class="flex min-w-0 flex-1 flex-col">
							<span dir="auto" class="truncate font-medium">
								{game.mySide === 'white'
									? nameOf(game.black)
									: game.mySide === 'black'
										? nameOf(game.white)
										: players}
							</span>
							<span class="text-sm text-muted-foreground">
								{game.playedOn ? formatDate(game.playedOn) : ''}
							</span>
						</span>
						<span class="shrink-0 font-semibold text-(--outcome-ink)">
							{outcome ? OUTCOMES[outcome] : (RESULTS[game.result] ?? '')}
						</span>
					</button>
				</li>
			{/each}
		</ul>
	</section>
{/if}

<style>
	/* It stands on a lip and sinks under a press, like the cards on Review. */
	[data-slot='latest-game'] {
		background: var(--outcome);
		box-shadow:
			inset 0 -3px 0 var(--outcome-lip),
			var(--elevation-1);
		transition:
			translate var(--duration-fast) var(--ease-out),
			box-shadow var(--duration-fast) var(--ease-out);
	}

	[data-slot='latest-game']:focus-visible {
		box-shadow:
			0 0 0 3px var(--ring),
			inset 0 -3px 0 var(--outcome-lip);
	}

	[data-slot='latest-game']:active {
		translate: 0 var(--press-depth);
		box-shadow: inset 0 -1px 0 var(--outcome-lip);
	}
</style>
