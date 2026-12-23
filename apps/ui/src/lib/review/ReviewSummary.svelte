<!--
	@component
	The game at a glance: how accurate both players were (FR-REV-04), the critical moments (FR-REV-06), the opening and the
	move that left it (FR-REV-13), and how many moves of each kind they made. Each kind has its seal and its name
	(FR-UI-03).
-->
<script lang="ts">
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { pieceImage } from '#lib/board/theme.ts';
	import San from '#lib/chess/San.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import type { Game } from '#lib/library/games.svelte.ts';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { m } from '#lib/paraglide/messages.js';
	import { LABELS } from './labels.ts';
	import type { Report } from './review.svelte.ts';
	import Seal from './Seal.svelte';

	interface Props {
		game: Game;
		report: Report;
		/** The half-move on the board. */
		ply: number;
		/** The moves by their half-move, as in `12... a5`. */
		nameOf: (ply: number) => string;
		/** What was wrong at a critical moment, in a few words. */
		textOf: (moment: Report['moments'][number]) => string;
		onselect: (ply: number) => void;
	}

	let { game, report, ply, nameOf, textOf, onselect }: Props = $props();

	const uid = $props.id();
	const look = $derived(boardLook.current);
	const tenths = new Intl.NumberFormat(getLocale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });

	/** Before the end of the review, the numbers would still change with every move. */
	const isKnown = $derived(report.status.kind !== 'reviewing');
	const kinds = $derived(
		report.white.counts
			.map((white, i) => ({ ...white, white: white.moves, black: report.black.counts[i]!.moves }))
			.filter(({ white, black }) => white + black > 0)
	);
</script>

{#snippet player(side: 'white' | 'black')}
	{@const { accuracy, rating } = report[side]}
	{@const name = game[side] === '?' ? m.games_unknown_player() : game[side]}
	<div class="grid min-w-0 content-start gap-1 rounded-md bg-muted p-3 compact:p-2">
		<div class="flex min-w-0 items-center gap-2">
			<img
				src={pieceImage(look.pieceSet, look.palette, side === 'white' ? 'w' : 'b', 'k')}
				alt={side === 'white' ? m.games_white() : m.games_black()}
				class={['size-6 shrink-0 rounded-sm', side === 'white' ? 'bg-board-dark' : 'bg-board-light']}
				draggable="false"
			/>
			<span dir="auto" class="truncate font-medium" title={name}>
				{game.mySide === side ? m.common_you() : name}
			</span>
		</div>
		<p>
			<span class="block text-xl font-semibold tabular-nums" data-slot="accuracy">
				{isKnown && accuracy !== null ? m.review_accuracy_of({ percent: tenths.format(accuracy) }) : '–'}
			</span>
			<span class="text-muted-foreground">{m.review_accuracy()}</span>
		</p>
		<p title={m.review_rating_help()}>
			<span class="block font-semibold tabular-nums" data-slot="rating">
				{!isKnown ? '–' : (rating ?? m.review_rating_unknown())}
			</span>
			<span class="text-muted-foreground">{m.review_rating()}</span>
		</p>
	</div>
{/snippet}

<div class="grid grid-cols-1 gap-4 text-sm compact:gap-3">
	<div class="grid grid-cols-pair gap-2">
		{@render player('white')}
		{@render player('black')}
	</div>

	<section aria-labelledby="{uid}-moments" class="grid grid-cols-1 gap-1">
		<h2 id="{uid}-moments" class="font-bold">{m.review_moments()}</h2>
		{#if report.moments.length > 0}
			<ol class="grid grid-cols-1">
				{#each report.moments as moment (moment.ply)}
					{@const played = report.positions[moment.ply]?.played}
					<li>
						<button
							type="button"
							aria-current={moment.ply === ply ? 'step' : undefined}
							class={[
								'flex min-h-9 w-full flex-wrap items-center gap-x-2 rounded-sm px-2 py-1 text-start outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12',
								moment.ply === ply ? 'bg-secondary' : 'hover:bg-muted'
							]}
							onclick={() => onselect(moment.ply)}
						>
							<span dir="ltr" class="flex items-center gap-1 font-medium tabular-nums">
								{#if played}
									<span title={LABELS[played.label]} aria-hidden="true" class="flex">
										<Seal kind={played.label} />
									</span>
								{/if}
								<San text={nameOf(moment.ply)} />
								{#if played}<span class="sr-only">{LABELS[played.label]}</span>{/if}
							</span>
							<span class={['ms-auto', moment.ply !== ply && 'text-muted-foreground']}>
								{textOf(moment)}
							</span>
						</button>
					</li>
				{/each}
			</ol>
		{:else if isKnown}
			<p class="text-muted-foreground">{m.review_no_moments()}</p>
		{/if}
	</section>

	<section aria-labelledby="{uid}-opening" class="grid grid-cols-1 gap-1">
		<h2 id="{uid}-opening" class="font-bold">{m.review_opening()}</h2>
		<p dir="auto">
			{game.eco && game.opening
				? m.review_opening_name({ eco: game.eco, name: game.opening })
				: m.review_opening_unknown()}
		</p>
		{#if report.leavesTheoryAt !== null}
			{@const leaves = report.leavesTheoryAt}
			<p class="flex flex-wrap items-center gap-x-1 text-muted-foreground">
				{m.review_leaves_theory()}
				<Button variant="link" class="min-h-7 px-1" onclick={() => onselect(leaves)}>
					<span dir="ltr"><San text={nameOf(leaves)} /></span>
				</Button>
			</p>
		{:else}
			<p class="text-muted-foreground">{m.review_all_theory()}</p>
		{/if}
	</section>

	{#if isKnown}
		<table class="w-full tabular-nums">
			<caption class="pb-1 text-start font-bold">{m.review_moves_by_quality()}</caption>
			<thead class="sr-only">
				<tr>
					<th scope="col">{m.review_quality()}</th>
					<th scope="col">{m.games_white()}</th>
					<th scope="col">{m.games_black()}</th>
				</tr>
			</thead>
			<tbody>
				{#each kinds as { label, white, black } (label)}
					<tr class="border-t">
						<th scope="row" class="py-1 text-start font-normal">
							<span class="flex flex-wrap items-center gap-x-2"><Seal kind={label} />{LABELS[label]}</span>
						</th>
						<td class="w-1/5 py-1 text-end">{white}</td>
						<td class="w-1/5 py-1 text-end">{black}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	{/if}
</div>
