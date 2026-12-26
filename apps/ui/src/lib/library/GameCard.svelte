<!--
	@component
	One game of the list. The whole card has the colour of how the game ended for the player: green for a win, red
	for a loss, grey for a draw. The word on it says the same (FR-ACC-05). A press anywhere on it opens the game, and
	like the app's buttons it stands on a lip and sinks under the press.
-->
<script lang="ts">
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import CheckIcon from '@lucide/svelte/icons/check';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import EyeOffIcon from '@lucide/svelte/icons/eye-off';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { pieceImage } from '#lib/board/theme.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		OUTCOMES,
		RESULTS,
		SPEEDS,
		formatDate,
		formatPlayer,
		formatPlayers,
		formatSource,
		formatTimeControl,
		isSavedAnalysis,
		winnerOf
	} from './format.ts';
	import type { Game } from './games.svelte.ts';
	import SpeedIcon from './SpeedIcon.svelte';

	interface Props {
		game: Game;
		/** Whether the menu of this game is open. */
		menuOpen: boolean;
		/** Whether the game is chosen, while the player chooses some. Otherwise `null`, and a press opens the game. */
		selected?: boolean | null;
		onselect?: () => void;
		onopen: () => void;
		/** Opens the menu at this button. */
		onmenu: (button: HTMLElement) => void;
	}

	let { game, menuOpen, selected = null, onselect, onopen, onmenu }: Props = $props();

	const look = $derived(boardLook.current);
	const outcome = $derived(game.outcome);
	const time = $derived(game.timeControl ? formatTimeControl(game.timeControl) : '');
	const players = $derived(formatPlayers(game));
	/** Shows on hover: the names in full, and what the pictures mean. */
	const details = $derived(
		[players, game.opening, game.speed && SPEEDS[game.speed], game.excluded && m.games_excluded()]
			.filter(Boolean)
			.join('\n')
	);
</script>

{#snippet player(side: 'white' | 'black')}
	{@const name = game[side]}
	{@const elo = side === 'white' ? game.whiteElo : game.blackElo}
	{@const me = game.mySide === side}
	{@const accuracy = side === 'white' ? game.whiteAccuracy : game.blackAccuracy}
	<div class="flex min-w-0 items-center gap-2">
		<!-- On a square of the other colour each king stands out, in every theme. -->
		<img
			src={pieceImage(look.pieceSet, look.palette, side === 'white' ? 'w' : 'b', 'k')}
			alt={side === 'white' ? m.games_white() : m.games_black()}
			class={[
				'size-6 shrink-0 rounded-sm @3xl:size-7 compact:size-6',
				side === 'white' ? 'bg-board-dark' : 'bg-board-light'
			]}
			draggable="false"
		/>
		<!-- A long name keeps its beginning, whichever way it is written. The player is bold, and in other people's
		     games the winner. -->
		<span
			dir="auto"
			class={[
				'truncate',
				(me || (game.mySide === null && winnerOf(game.result) === side)) && 'font-semibold'
			]}
		>
			{me ? m.common_you() : formatPlayer(name)}
		</span>
		{#if elo !== null}
			<span class="shrink-0 text-sm text-muted-foreground tabular-nums">{elo}</span>
		{/if}
		{#if accuracy !== null}
			{@const percent = Math.round(accuracy)}
			<span class="shrink-0 rounded-sm bg-card px-1 text-sm text-card-foreground tabular-nums">
				<span aria-hidden="true" title={m.games_accuracy_of({ percent })}>
					{m.review_accuracy_of({ percent })}
				</span>
				<span class="sr-only">{m.games_accuracy_of({ percent })}</span>
			</span>
		{/if}
	</div>
{/snippet}

<div
	data-slot="game-card"
	data-outcome={outcome ?? 'none'}
	title={details}
	class={[
		'relative grid h-full grid-cols-game-narrow grid-rows-game-narrow items-center gap-x-2 rounded-lg px-3 pt-1 pb-2 text-base @3xl:grid-cols-game @3xl:grid-rows-1 @3xl:gap-x-4 @3xl:px-4',
		game.excluded && 'text-muted-foreground'
	]}
>
	<!-- It covers the card, except the button of the menu. -->
	<button
		type="button"
		class="absolute inset-0 rounded-lg outline-none focus-visible:ring-3 focus-visible:ring-ring"
		{...selected === null
			? {
					'aria-label': isSavedAnalysis(game)
						? m.games_open_analysis({ game: players })
						: m.games_open({ game: players }),
					onclick: onopen
				}
			: {
					role: 'checkbox',
					'aria-checked': selected,
					'aria-label': m.games_select_game({ game: players }),
					onclick: onselect
				}}
	></button>

	<div
		class="hidden h-12 w-16 flex-col items-center justify-center rounded-md bg-card text-card-foreground @xs:flex @3xl:h-16 @3xl:gap-1 compact:h-12 compact:gap-0"
	>
		{#if game.speed}
			<SpeedIcon speed={game.speed} class="size-5 @3xl:size-6 compact:size-5" />
			<!-- In words where there is no time to show. -->
			<span class={time ? 'sr-only' : 'max-w-full truncate text-sm'}>
				{SPEEDS[game.speed]}
			</span>
		{/if}
		<!-- `3+2` is not text from right to left, even where `1 day` is. -->
		{#if time}
			<span dir="auto" class="text-sm font-medium tabular-nums">{time}</span>
		{/if}
	</div>

	<div class="col-start-2 flex min-w-0 flex-col gap-1 compact:gap-0">
		{#if isSavedAnalysis(game)}
			<span class="truncate font-semibold">{players}</span>
		{:else}
			{@render player('white')}
			{@render player('black')}
			{#if game.opening}
				<!-- Where there is no room for it, it shows on hover. -->
				<span class="hidden truncate text-sm text-muted-foreground @3xl:block">{game.opening}</span>
			{/if}
		{/if}
	</div>

	<div class="col-start-3 flex flex-col text-end @3xl:text-start">
		{#if outcome}
			<span class="font-semibold text-(--outcome-ink)">{OUTCOMES[outcome]}</span>
		{/if}
		{#if RESULTS[game.result]}
			<!-- White's half stays on the left. -->
			<span
				dir="ltr"
				class={[
					'tabular-nums rtl:text-start @3xl:rtl:text-end',
					outcome ? 'text-sm text-muted-foreground' : 'font-semibold'
				]}
			>
				{RESULTS[game.result]}
			</span>
		{:else}
			<span class="text-sm text-muted-foreground">{m.games_no_result()}</span>
		{/if}
	</div>

	<!-- One line under the players, or two more columns where there is room. -->
	<div class="col-span-full flex items-center justify-between gap-2 @3xl:contents">
		<div
			class="flex min-w-0 flex-col text-sm whitespace-nowrap text-muted-foreground tabular-nums @3xl:col-start-4 @3xl:text-end"
		>
			<span>{game.playedOn ? formatDate(game.playedOn) : ''}</span>
			<span class="flex min-w-0 gap-x-3 @3xl:flex-col">
				<span>{m.games_moves({ moves: game.moves })}</span>
				<span class="truncate">{formatSource(game.source)}</span>
			</span>
		</div>

		<div class="flex items-center justify-end gap-2 @3xl:col-start-5">
			{#if game.excluded}
				<EyeOffIcon class="size-4 shrink-0" aria-hidden="true" />
				<span class="sr-only">{m.games_excluded()}</span>
			{/if}
			<!-- Shows what a press on the card does. The button that covers the card takes the press. -->
			{#if selected === null}
				<span
					aria-hidden="true"
					class={[buttonVariants({ variant: 'outline' }), 'pointer-events-none text-foreground']}
				>
					<ChartLineIcon data-icon="inline-start" />
					{isSavedAnalysis(game) ? m.review_analyze() : m.games_open_short()}
				</span>
				<Button
					variant="ghost"
					size="icon"
					class="relative"
					aria-label={m.games_actions_for({ game: players })}
					aria-haspopup="menu"
					aria-expanded={menuOpen}
					onclick={(event) => onmenu(event.currentTarget)}
				>
					<EllipsisIcon />
				</Button>
			{:else}
				<span
					aria-hidden="true"
					class={[
						'pointer-events-none grid size-6 place-items-center rounded-sm border-2',
						selected ? 'border-primary bg-primary text-primary-foreground' : 'border-foreground bg-card'
					]}
				>
					{#if selected}<CheckIcon class="size-4" />{/if}
				</span>
			{/if}
		</div>
	</div>
</div>

<style>
	[data-slot='game-card'] {
		background: var(--outcome);
		box-shadow:
			inset 0 -4px 0 var(--outcome-lip),
			var(--elevation-1);
		transition:
			translate var(--duration-fast) var(--ease-out),
			box-shadow var(--duration-fast) var(--ease-out);
	}

	@media (hover: hover) {
		[data-slot='game-card']:hover {
			translate: 0 -1px;
			box-shadow:
				inset 0 -4px 0 var(--outcome-lip),
				var(--elevation-2);
		}
	}

	/* Pressed like a button: it sinks, and the lip gets as much thinner. */
	[data-slot='game-card']:has(> button:active) {
		translate: 0 var(--press-depth);
		box-shadow: inset 0 -2px 0 var(--outcome-lip);
	}
</style>
