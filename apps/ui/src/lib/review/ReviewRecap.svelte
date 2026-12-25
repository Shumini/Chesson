<!--
	@component
	The game in numbers, in front of the review (FR-REV-22): how it ended, and a table with a column for each player and a
	row for each number: the accuracy, the estimated Elo, and how many moves of each kind they played. One button leads on
	to the review. While the engine still works, the recap fills in, and the player doesn't have to wait for it.
-->
<script lang="ts">
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import { cubicOut } from 'svelte/easing';
	import { prefersReducedMotion, Tween } from 'svelte/motion';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { motionDuration, pieceImage } from '#lib/board/theme.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { formatDate, formatPlayers, winnerOf } from '#lib/library/format.ts';
	import type { Game } from '#lib/library/games.svelte.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { LABELS, type Label } from './labels.ts';
	import type { Report } from './review.svelte.ts';
	import Seal from './Seal.svelte';

	interface Props {
		game: Game;
		report: Report;
		open: boolean;
		/** Where the focus goes when the player goes on to the review. */
		onclosed: () => void;
	}

	let { game, report, open = $bindable(), onclosed }: Props = $props();

	type Side = 'white' | 'black';
	const look = $derived(boardLook.current);
	const tenths = new Intl.NumberFormat(getLocale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });

	const winner = $derived(winnerOf(game.result));
	const name = (side: Side) => (game[side] === '?' ? m.games_unknown_player() : game[side]);
	const shortName = (side: Side) => (game.mySide === side ? m.common_you() : name(side));

	const title = $derived.by(() => {
		if (game.outcome === 'won') return m.recap_you_won();
		if (game.outcome === 'lost') return m.recap_you_lost();
		if (winner) return m.recap_won({ name: name(winner) });
		return game.result === '1/2-1/2' ? m.recap_drawn() : m.recap_no_result();
	});
	const about = $derived([
		...(game.playedOn ? [formatDate(game.playedOn)] : []),
		m.games_moves({ moves: game.moves })
	]);

	/** Before the end of the review, these numbers would still change with every move. */
	const isKnown = $derived(report.status.kind !== 'reviewing');

	const kinds = $derived(
		report.white.counts.map(({ label, moves }, i) => ({
			label,
			white: moves,
			black: report.black.counts[i]!.moves
		}))
	);

	let numbers = $state<HTMLElement | null>(null);
	/** The numbers count up from 0, together. */
	const grown = new Tween(0, { easing: cubicOut });
	$effect(() => {
		if (!numbers || !isKnown) return;
		const duration = prefersReducedMotion.current ? 0 : motionDuration(numbers, '--duration-slow');
		void grown.set(1, { duration });
	});
	const counted = (value: number) => (isKnown ? Math.round(value * grown.current) : value);

	const accuracyOf = (side: Side) => {
		const { accuracy } = report[side];
		if (!isKnown || accuracy === null) return '–';
		return m.review_accuracy_of({ percent: tenths.format(accuracy * grown.current) });
	};
	const ratingOf = (side: Side) => {
		const { rating } = report[side];
		if (!isKnown) return '–';
		return rating === null ? m.review_rating_unknown() : `${counted(rating)}`;
	};
</script>

<!-- It fades in without growing: while a dialog grows, WebKit draws a sticky footer too high, and a press can miss it. -->
<Dialog.Root bind:open>
	<Dialog.Content
		showCloseButton={false}
		class="@container block bg-card p-0 data-closed:zoom-out-100 data-open:zoom-in-100 sm:max-w-lg"
		data-slot="recap"
		onCloseAutoFocus={(event) => {
			event.preventDefault();
			onclosed();
		}}
	>
		<div bind:this={numbers} data-part="numbers" class="relative mx-4 mt-4 @md:mx-6">
			<Dialog.Header class="gap-0 pb-3 text-center" data-part="result">
				<Dialog.Title class="px-0 text-2xl pointer-coarse:px-0">{title}</Dialog.Title>
				<Dialog.Description class="sr-only">{joined(about)}</Dialog.Description>
			</Dialog.Header>
			{#if report.status.kind === 'reviewing'}
				<div data-part="progress" class="grid gap-1">
					<Progress max={report.of} value={report.done} aria-label={m.review_progress_label()} />
					<p aria-hidden="true" class="text-muted-foreground">
						{m.review_progress({ done: report.done, count: report.of })}
					</p>
				</div>
			{/if}

			<table aria-label={m.recap_numbers()} class="w-full table-fixed tabular-nums">
				<colgroup>
					<col />
					<col data-part="column" />
					<col class="w-12" />
					<col data-part="column" />
				</colgroup>
				<thead>
					<tr class="align-top">
						<td></td>
						{@render player('white')}
						<td></td>
						{@render player('black')}
					</tr>
				</thead>
				<tbody>
					<tr>
						<th scope="row">{m.review_accuracy()}</th>
						{@render figure(accuracyOf('white'))}
						<td></td>
						{@render figure(accuracyOf('black'))}
					</tr>
					<tr title={m.review_rating_help()}>
						<th scope="row">{m.review_rating()}</th>
						{@render figure(ratingOf('white'))}
						<td></td>
						{@render figure(ratingOf('black'))}
					</tr>
				</tbody>
				<tbody>
					{#each kinds as { label, white, black } (label)}
						<tr>
							<th scope="row">{LABELS[label]}</th>
							{@render count(label, white)}
							<td><Seal kind={label} class="mx-auto size-6" /></td>
							{@render count(label, black)}
						</tr>
					{/each}
				</tbody>
			</table>
			<div role="status">
				{#if report.status.kind === 'stopped'}
					<p class="pt-2">{m.review_stopped()}</p>
				{/if}
			</div>
		</div>

		<Dialog.Footer
			class="sticky bottom-0 flex-row flex-wrap justify-center gap-3 bg-card px-4 pt-3 pb-4 sm:justify-center @md:px-6"
		>
			<Button variant="outline" size="lg" class="min-w-32" href="/history">{m.review_all_games()}</Button>
			<Button size="lg" class="min-w-32" onclick={() => (open = false)} autofocus>
				{m.recap_start()}
				<ArrowRightIcon data-icon="inline-end" class="rtl:-scale-x-100" />
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<!-- The head of a player's column. -->
{#snippet player(side: Side)}
	{@const elo = side === 'white' ? game.whiteElo : game.blackElo}
	<th scope="col" data-winner={winner === side || undefined}>
		<span data-part="player" class="grid justify-items-center gap-1">
			<img
				src={pieceImage(look.pieceSet, look.palette, side === 'white' ? 'w' : 'b', 'k')}
				alt={side === 'white' ? m.games_white() : m.games_black()}
				class={['size-9 rounded-md', side === 'white' ? 'bg-board-dark' : 'bg-board-light']}
				draggable="false"
			/>
			<span class="grid">
				<span dir="auto" class="font-bold wrap-anywhere">{shortName(side)}</span>
				{#if elo !== null}
					<span class="font-normal text-muted-foreground">{elo}</span>
				{/if}
			</span>
		</span>
	</th>
{/snippet}

{#snippet figure(value: string)}
	<td class="text-base font-bold">{value}</td>
{/snippet}

<!-- In the colour of the seal, so that what was played catches the eye. The seal and the name of the row say the same. -->
{#snippet count(label: Label, moves: number)}
	<td
		class={['text-base', moves === 0 ? 'text-muted-foreground' : 'font-bold']}
		style:color={moves === 0 ? undefined : `var(--move-${label})`}
	>
		{counted(moves)}
	</td>
{/snippet}

<style>
	[data-part='numbers'] {
		--column: 25%;
		--seals: var(--spacing-12);
	}

	@container (min-width: 28rem) {
		[data-part='numbers'] {
			--column: 30%;
		}
	}

	[data-part='column'] {
		width: var(--column);
	}

	/* Above both players: as wide as their columns with the seals between them. */
	[data-part='numbers'] :global([data-part='result']) {
		width: calc(2 * var(--column) + var(--seals));
		margin-inline-start: auto;
	}

	/* Beside the players, where the table has nothing, so that nothing moves when it goes. */
	[data-part='progress'] {
		position: absolute;
		inset-block-start: 0;
		inset-inline-start: 0;
		width: calc(100% - 2 * var(--column) - var(--seals));
	}

	th[scope='row'] {
		font-weight: var(--font-weight-medium);
		text-align: start;
	}

	td,
	th[scope='col'] {
		text-align: center;
	}

	thead th {
		padding: 0 var(--spacing-1) var(--spacing-2);
	}

	tbody :is(td, th) {
		padding-block: var(--spacing-1);
	}

	/* The numbers of the whole game stand apart from those of the kinds. */
	tbody {
		border-block-start: 1px solid var(--border);
	}

	/* In a low window, the king stands beside the name, so that every row is in view. */
	@media (height < 700px) {
		[data-part='player'] {
			display: flex;
			align-items: center;
			justify-content: center;
			column-gap: var(--spacing-2);
		}
	}

	/* The king of the winner stands on gold. The title says who won, too (FR-ACC-05). */
	[data-winner] img {
		box-shadow: 0 0 0 3px var(--winner);
	}
</style>
