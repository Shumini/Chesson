<!--
	@component
	A puzzle rush on the Train screen (FR-TAC-07): the choice of a run, the run with its clock, score and mistakes, and
	how it went, with every puzzle to look at again.
-->
<script lang="ts">
	import ArrowUpRightIcon from '@lucide/svelte/icons/arrow-up-right';
	import CircleDashedIcon from '@lucide/svelte/icons/circle-dashed';
	import { tick } from 'svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import type { Step } from '#lib/analyze/analyze.svelte.ts';
	import { Announcer } from '#lib/analyze/announcer.svelte.ts';
	import StepButtons from '#lib/analyze/StepButtons.svelte';
	import { commands } from '#lib/bindings.ts';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import DescribeDialog from '#lib/chess/DescribeDialog.svelte';
	import Sentence from '#lib/chess/Sentence.svelte';
	import { inSentence } from '#lib/chess/sentence.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { formatTime } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import Seal from '#lib/review/Seal.svelte';
	import { aboutPuzzle, clockText } from './format.ts';
	import { MODES, type InTask } from './mode.svelte.ts';
	import ModeHeading from './ModeHeading.svelte';
	import PuzzleBoard from './PuzzleBoard.svelte';
	import PuzzleMoves from './PuzzleMoves.svelte';
	import type { Kind, Rush } from './rush.svelte.ts';

	interface Props {
		rush: Rush;
		/** The task of the day that asks for a run of this kind. */
		inTask?: (InTask & { kind: Kind }) | null;
		/** Goes on with the puzzle that has this number on the Analyze screen. */
		onanalyse: (number: number) => void;
		/** The player has the app offline. */
		offline?: boolean;
	}

	let { rush, inTask = null, onanalyse, offline = false }: Props = $props();

	const MISTAKES = 3;
	const KINDS: Record<Kind, string> = {
		threeMinutes: m.rush_three_minutes(),
		fiveMinutes: m.rush_five_minutes(),
		survival: m.rush_survival()
	};
	const ENDS = {
		timeUp: m.rush_over_time(),
		missed: m.rush_over_missed(),
		stopped: m.rush_over_stopped()
	};
	/** When a screen reader is told how much time is left, in seconds. */
	const TOLD = [60, 10];

	const { board, run, isOver } = $derived(rush);
	const puzzle = $derived(board.puzzle);
	const bests = $derived(rush.state?.bests ?? []);
	/** The runs to choose from. */
	const choices = $derived(inTask ? bests.filter(({ kind }) => kind === inTask.kind) : bests);
	const isGoingOn = $derived(run !== null && !isOver);
	const best = $derived(bests.find(({ kind }) => kind === run?.kind)?.best ?? 0);

	/** What happens now, in a few words. */
	const verdict = $derived.by((): { title: string; text: string } => {
		if (rush.isShowingResult && run) {
			if (!board.wrong) return { title: m.training_right(), text: m.rush_next_harder() };
			const words = { mistake: run.missed, most: MISTAKES };
			return {
				title: m.training_wrong({ move: inSentence(board.wrong.san) }),
				text: run.missed < MISTAKES ? m.rush_that_was_mistake(words) : m.rush_that_was_last_mistake()
			};
		}
		if ((puzzle?.moves.length ?? 0) > 1) return { title: m.training_right(), text: m.training_right_go_on() };
		return {
			title: board.side === 'w' ? m.training_white_to_move() : m.training_black_to_move(),
			text:
				run?.isRunning === false && run.millisecondsLeft !== null
					? m.rush_time_starts()
					: m.training_find_best()
		};
	});
	/** Why the run is over, and how it compares. */
	const ending = $derived(
		!run?.end
			? ''
			: [
					m.common_sentence({ text: ENDS[run.end] }),
					run.isBest ? m.rush_new_best() : best > 0 ? m.rush_your_best({ score: best }) : ''
				]
					.filter(Boolean)
					.join(' ')
	);

	/** What a screen reader is told: how the last puzzle went, then the next one. */
	const spoken = $derived.by(() => {
		if (!run) return '';
		if (rush.isShowingResult)
			return board.wrong
				? `${m.training_wrong({ move: sanToSpeech(board.wrong.san) })}. ${verdict.text}`
				: `${m.common_sentence({ text: verdict.title })} ${m.rush_solved({ count: run.solved })}`;
		const move = board.last ? m.common_sentence({ text: sanToSpeech(board.last.san) }) : '';
		if (isOver) return move;
		return [move, m.common_sentence({ text: verdict.title }), verdict.text].filter(Boolean).join(' ');
	});
	const announcer = new Announcer(
		() => [puzzle?.number, board.fen, rush.isShowingResult].join(),
		() => spoken
	);
	const told = $derived.by(() => {
		if (isOver && run?.end) return `${m.rush_solved({ count: run.solved })} ${ending}`;
		if (!run?.isRunning || rush.secondsLeft === null) return '';
		// It stays for a few seconds, so that it is read even after something else.
		const mark = TOLD.find((mark) => rush.secondsLeft! <= mark && rush.secondsLeft! > mark - 5);
		return mark === undefined ? '' : m.rush_time_left({ time: formatTime(mark) });
	});

	let heading = $state<ModeHeading>();
	let input = $state<HTMLElement>();
	let describing = $state(false);

	/** After a button that may have gone. */
	async function andKeepFocus(work: Promise<void>) {
		await work;
		await tick();
		if (document.activeElement === document.body) heading?.focus();
	}
	const start = (kind: Kind) => void andKeepFocus(rush.start(kind));
	const stop = () => void andKeepFocus(rush.stop());

	async function playTyped(uci: string) {
		await rush.play(uci);
		await tick();
		// The field goes with the end of the run.
		if (!input) heading?.focus();
	}
	$effect(() => {
		// So does the focus, if it is the time that ends it.
		if (isOver && document.activeElement === document.body) heading?.focus();
	});

	const stepTo = (step: Step) => ({
		run: () => board.go(step),
		disabled: () => board.target(step) === null
	});
	offerActions({
		'first-move': stepTo('first'),
		'previous-move': stepTo('previous'),
		'next-move': stepTo('next'),
		'last-move': stepTo('last'),
		'end-run': { run: stop, disabled: () => !isGoingOn },
		'describe-position': { run: () => (describing = true) }
	});
</script>

{#snippet position()}
	<PuzzleBoard {board} play={rush.play} onerror={(message) => (rush.error = message)} />
{/snippet}

<!-- A run to choose, with the best score so far. -->
{#snippet choice(kind: Kind, isExplained = true)}
	{@const score = bests.find((best) => best.kind === kind)?.best ?? null}
	<Button
		size="lg"
		variant="outline"
		class="h-auto flex-wrap justify-between gap-y-0 py-2"
		onclick={() => start(kind)}
	>
		<span class="flex flex-wrap items-baseline gap-x-2">
			{KINDS[kind]}
			{#if kind === 'survival' && isExplained}
				<span class="font-normal">{m.rush_survival_help()}</span>
			{/if}
		</span>
		<span class="font-normal tabular-nums">
			{score === null ? m.rush_no_best() : m.rush_best({ score })}
		</span>
	</Button>
{/snippet}

{#snippet number(name: string, value: string | number)}
	<div class="grid rounded-lg bg-muted px-3 py-2">
		<dt class="text-sm">{name}</dt>
		<dd class="text-2xl font-bold tabular-nums">{value}</dd>
	</div>
{/snippet}

{#snippet panel()}
	<Card.Root size="sm" class="min-h-min flex-1" data-board-keys>
		<Card.Header>
			<div class="flex flex-wrap items-center justify-between gap-2">
				<ModeHeading bind:this={heading} now="rush" isFixed={inTask !== null} />
				{#if run}<p class="text-sm text-muted-foreground">{KINDS[run.kind]}</p>{/if}
			</div>
			<p role="status" class="sr-only">{announcer.text}</p>
			<p role="status" class="sr-only">{told}</p>
			{#if rush.error}
				<p class="text-sm text-destructive" role="alert">{rush.error}</p>
			{/if}
		</Card.Header>

		{#if !run}
			<div class="flex min-h-min flex-1 flex-col gap-3 px-(--card-spacing)">
				<div class="grid gap-1 rounded-lg bg-muted p-3">
					<p class="text-base font-bold">{m.rush_rules_title()}</p>
					<p class="text-sm">{m.rush_rules()}</p>
				</div>
				<div class="grid gap-2">
					{#each choices as { kind } (kind)}{@render choice(kind)}{/each}
				</div>
			</div>
		{:else if isGoingOn}
			<div class="flex min-h-min flex-1 flex-col gap-3 px-(--card-spacing)">
				<dl class="grid grid-cols-pair gap-2">
					{#if rush.secondsLeft !== null}
						{@render number(m.rush_time(), clockText(rush.secondsLeft))}
					{/if}
					{@render number(m.rush_score(), run.solved)}
				</dl>
				<p class="flex flex-wrap items-center justify-between gap-2 text-sm">
					<span>{m.rush_mistakes()}</span>
					<span class="sr-only">{m.rush_mistakes_of({ mistakes: run.missed, most: MISTAKES })}</span>
					<span class="flex gap-1" aria-hidden="true" data-slot="rush-mistakes">
						{#each { length: MISTAKES }, i (i)}
							{#if i < run.missed}
								<Seal kind="miss" />
							{:else}
								<CircleDashedIcon class="size-5 text-muted-foreground" />
							{/if}
						{/each}
					</span>
				</p>
				<div class="grid gap-1 rounded-lg bg-muted p-3" data-slot="puzzle-verdict">
					<p class="text-base font-bold"><Sentence text={verdict.title} /></p>
					<p class="text-sm">{verdict.text}</p>
				</div>
				<PuzzleMoves {board} />
			</div>
			<Card.Footer class="flex-col items-stretch gap-3">
				<div bind:this={input}>
					<MoveInput isSecondary fen={board.question} suggest={commands.suggestMoves} onplay={playTyped} />
				</div>
				<Button variant="ghost" onclick={stop}>{m.rush_end()}</Button>
			</Card.Footer>
		{:else if run.end}
			<div class="flex min-h-min flex-1 flex-col gap-3">
				<div class="mx-(--card-spacing) grid gap-1 rounded-lg bg-muted p-3" data-slot="rush-outcome">
					<p class="text-2xl font-bold">{m.rush_solved_short({ count: run.solved })}</p>
					<p class="text-sm">{ending}</p>
				</div>
				<div class="grid gap-2 px-(--card-spacing)">
					{#if inTask?.isFinished}
						<Button size="lg" onclick={inTask.onfinish}>{m.today_finish()}</Button>
					{:else}
						<Button size="lg" onclick={() => start(run.kind)}>{m.rush_again()}</Button>
					{/if}
					<div class="grid grid-cols-pair gap-2">
						{#each choices as { kind } (kind)}
							{#if kind !== run.kind}{@render choice(kind, false)}{/if}
						{/each}
					</div>
				</div>
				{#if run.done.length > 0}
					<ScrollArea class="min-h-16 flex-1 contain-size">
						<ol class="flex flex-wrap gap-2 px-(--card-spacing) py-1" aria-label={m.rush_puzzles()}>
							{#each run.done as { number, result }, i (number)}
								{#if result && result.puzzleRating !== null}
									{@const words = { place: i + 1, rating: result.puzzleRating }}
									<li>
										<Button
											variant="outline"
											class="tabular-nums aria-pressed:ring-2 aria-pressed:ring-foreground"
											aria-pressed={number === puzzle?.number}
											aria-label={result.solved ? m.rush_puzzle_solved(words) : m.rush_puzzle_missed(words)}
											onclick={() => rush.look(number)}
										>
											<Seal kind={result.solved ? 'good' : 'miss'} />
											{result.puzzleRating}
										</Button>
									</li>
								{/if}
							{/each}
						</ol>
					</ScrollArea>
				{/if}
			</div>
			{#if puzzle?.result}
				<Card.Footer class="flex-col items-stretch gap-3">
					<PuzzleMoves {board} />
					<p class="text-sm text-muted-foreground">{aboutPuzzle(puzzle.result)}</p>
					<StepButtons analyze={board} />
					<div class="grid grid-cols-pair gap-2">
						<Button variant="outline" onclick={() => onanalyse(puzzle.number)}>{m.review_analyze()}</Button>
						<Button
							variant="ghost"
							title={m.training_game_help()}
							disabled={offline}
							onclick={() => void rush.openGame()}
						>
							{m.training_game()}
							<ArrowUpRightIcon data-icon="inline-end" class="rtl:-scale-x-100" />
						</Button>
					</div>
				</Card.Footer>
			{/if}
		{/if}
	</Card.Root>
{/snippet}

<DescribeDialog bind:open={describing} fen={board.fen} />

<BoardScreen board={position} {panel} panelLabel={MODES.rush} />
