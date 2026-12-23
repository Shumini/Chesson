<!--
	@component
	The game in numbers, in front of the review (FR-REV-22): how it ended, between the two players with their accuracy and
	estimated Elo, and how many moves of each kind they played, White on the left and Black on the right. One button leads
	on to the review. While the engine still works, the recap fills in, and the player doesn't have to wait for it.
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
	import { formatDate, formatPlayers, outcomeFor, winnerOf } from '#lib/library/format.ts';
	import type { Game } from '#lib/library/games.svelte.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { LABELS } from './labels.ts';
	import { highlightOf } from './recap.ts';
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

	const outcome = $derived(outcomeFor(game.mySide, game.result));
	const winner = $derived(winnerOf(game.result));
	const name = (side: Side) => (game[side] === '?' ? m.games_unknown_player() : game[side]);
	const shortName = (side: Side) => (game.mySide === side ? m.common_you() : name(side));

	const title = $derived.by(() => {
		if (outcome === 'won') return m.recap_you_won();
		if (outcome === 'lost') return m.recap_you_lost();
		if (winner) return m.recap_won({ name: name(winner) });
		return game.result === '1/2-1/2' ? m.recap_drawn() : m.recap_no_result();
	});
	const about = $derived([
		...(game.playedOn ? [formatDate(game.playedOn)] : []),
		m.games_moves({ moves: game.moves })
	]);

	/** Before the end of the review, these numbers would still change with every move. */
	const isKnown = $derived(report.status.kind !== 'reviewing');
	const highlight = $derived(isKnown ? highlightOf(report, game.mySide) : null);
	const praise = $derived.by(() => {
		if (!highlight) return null;
		const { kind, moves: count, side } = highlight;
		return side === game.mySide
			? m.recap_you_played({ kind, count })
			: m.recap_player_played({ kind, count, name: name(side) });
	});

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
</script>

<Dialog.Root bind:open>
	<Dialog.Content
		showCloseButton={false}
		class="@container block bg-background p-0 sm:max-w-2xl"
		data-slot="recap"
		onCloseAutoFocus={(event) => {
			event.preventDefault();
			onclosed();
		}}
	>
		<div bind:this={numbers} class="grid gap-2 px-3 pt-3 tabular-nums @xl:gap-4 @xl:px-6 @xl:pt-6">
			<!-- White, how it ended, Black. In a narrow window, how it ended stands above both. -->
			<div class="grid grid-cols-2 gap-2 @xl:grid-cols-recap @xl:gap-4">
				<Dialog.Header
					class="relative col-span-2 items-center justify-center gap-0 @xl:gap-1 text-center @xl:order-2 @xl:col-span-1"
				>
					{#if highlight}
						<Seal kind={highlight.kind} class="my-1 size-16 @xl:my-2 @xl:size-art" isStamped />
					{:else if !isKnown}
						<!-- Where the seal will be pressed on, so that nothing moves then. -->
						<div
							class="my-1 size-16 rounded-full border-2 border-dashed border-input @xl:my-2 @xl:size-art"
						></div>
					{/if}
					<Dialog.Title class="relative px-0 text-2xl pointer-coarse:pe-0">{title}</Dialog.Title>
					<Dialog.Description class="relative">{joined(about)}</Dialog.Description>
					<div role="status" class="relative w-full">
						{#if praise}
							<p class="font-semibold">{praise}</p>
						{:else if report.status.kind === 'reviewing'}
							<div class="mt-2 grid gap-1">
								<Progress max={report.of} value={report.done} aria-label={m.review_progress_label()} />
								<p aria-hidden="true">
									{m.review_progress({ done: report.done, count: report.of })}
								</p>
							</div>
						{/if}
						{#if report.status.kind === 'stopped'}
							<p class="mt-1">{m.review_stopped()}</p>
						{/if}
					</div>
				</Dialog.Header>
				{@render player('white')}
				{@render player('black')}
			</div>

			<ul aria-label={m.recap_numbers()} class="grid grid-cols-kinds gap-2 @xl:gap-3">
				{#each kinds as { label, white, black } (label)}
					<li data-part="card" class="grid content-center gap-1 rounded-md bg-card pt-2 pb-3 text-center">
						<span class="sr-only">
							{m.recap_kind({
								kind: LABELS[label],
								first: shortName('white'),
								firstMoves: white,
								second: shortName('black'),
								secondMoves: black
							})}
						</span>
						<span aria-hidden="true" class="flex items-center justify-center @xl:gap-3">
							{@render count('white', white)}
							<Seal kind={label} class="size-9 @xl:size-seal-large" />
							{@render count('black', black)}
						</span>
						<span aria-hidden="true" class="font-semibold">{LABELS[label]}</span>
					</li>
				{/each}
			</ul>
		</div>

		<Dialog.Footer
			class="sticky bottom-0 flex-row flex-wrap justify-center gap-3 bg-background px-3 pt-2 pb-3 sm:justify-center @xl:px-6 @xl:pt-3 @xl:pb-4"
		>
			<Button variant="outline" size="lg" class="min-w-32" href="/review">{m.review_all_games()}</Button>
			<Button size="lg" class="min-w-32" onclick={() => (open = false)} autofocus>
				{m.recap_start()}
				<ArrowRightIcon data-icon="inline-end" class="rtl:-scale-x-100" />
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

{#snippet player(side: Side)}
	{@const elo = side === 'white' ? game.whiteElo : game.blackElo}
	{@const { accuracy, rating } = report[side]}
	<div
		data-part="card"
		role="group"
		aria-label={shortName(side)}
		data-winner={winner === side || undefined}
		class={[
			'grid content-start gap-2 rounded-lg bg-card px-3 pt-3 pb-3 text-center @xl:content-center @xl:pb-4',
			side === 'white' ? '@xl:order-1' : '@xl:order-3'
		]}
	>
		<div class="flex items-center justify-center gap-2">
			<img
				src={pieceImage(look.pieceSet, look.palette, side === 'white' ? 'w' : 'b', 'k')}
				alt={side === 'white' ? m.games_white() : m.games_black()}
				class={['size-10 rounded-md', side === 'white' ? 'bg-board-dark' : 'bg-board-light']}
				draggable="false"
			/>
			<div class="min-w-0 text-start">
				<p dir="auto" class="text-base font-bold wrap-anywhere">{shortName(side)}</p>
				{#if elo !== null}
					<p class="text-muted-foreground">{elo}</p>
				{/if}
			</div>
		</div>
		<dl class="grid gap-1">
			{@render figure(
				m.review_accuracy(),
				accuracy === null ? '–' : m.review_accuracy_of({ percent: tenths.format(accuracy * grown.current) })
			)}
			{@render figure(
				m.review_rating(),
				rating === null ? null : `${counted(rating)}`,
				m.review_rating_help()
			)}
		</dl>
	</div>
{/snippet}

{#snippet figure(label: string, value: string | null, help?: string)}
	<div class="flex flex-col-reverse" title={help}>
		<dt class="text-muted-foreground">{label}</dt>
		{#if isKnown && value === null}
			<dd class="font-semibold leading-8">{m.review_rating_unknown()}</dd>
		{:else}
			<dd class="text-2xl font-bold">{isKnown ? value : '–'}</dd>
		{/if}
	</div>
{/snippet}

<!-- On the colour of the side that played them. -->
{#snippet count(side: Side, moves: number)}
	<span
		class={[
			'relative grid min-w-7 place-items-center rounded-sm px-1 text-base',
			moves === 0
				? 'text-muted-foreground'
				: side === 'white'
					? 'bg-eval-white font-bold text-eval-black ring-1 ring-border'
					: 'bg-eval-black font-bold text-eval-white ring-1 ring-border'
		]}
	>
		{counted(moves)}
	</span>
{/snippet}

<style>
	/* Pieces of card that lie on the page, as the games in the list do. */
	[data-part='card'] {
		box-shadow:
			inset 0 0 0 1px var(--face-line),
			inset 0 -4px 0 var(--edge),
			var(--elevation-1);
	}

	/* The title says who won, too (FR-ACC-05). */
	[data-part='card'][data-winner] {
		box-shadow:
			inset 0 0 0 3px var(--winner),
			inset 0 -6px 0 var(--winner),
			var(--elevation-1);
	}
</style>
