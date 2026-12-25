<!--
	@component
	Rated puzzles on the Train screen (UF-05): the board, how the puzzle goes, the themes to choose from, and the rating.
-->
<script lang="ts">
	import ArrowUpRightIcon from '@lucide/svelte/icons/arrow-up-right';
	import { onMount, tick, untrack } from 'svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { Announcer } from '#lib/analyze/announcer.svelte.ts';
	import type { Step } from '#lib/analyze/analyze.svelte.ts';
	import StepButtons from '#lib/analyze/StepButtons.svelte';
	import { commands } from '#lib/bindings.ts';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import DescribeDialog from '#lib/chess/DescribeDialog.svelte';
	import San from '#lib/chess/San.svelte';
	import Sentence from '#lib/chess/Sentence.svelte';
	import { inSentence } from '#lib/chess/sentence.ts';
	import { sanToSpeech } from '#lib/chess/speech.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { listed } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import PuzzleBoard from './PuzzleBoard.svelte';
	import RatingProgress from './RatingProgress.svelte';
	import { changeText, movesOf, spokenChange, timeText } from './format.ts';
	import ThemePicker from './ThemePicker.svelte';
	import { themeName } from './themes.ts';
	import type { Action, Training } from './training.svelte.ts';

	interface Props {
		training: Training;
		/** Goes on with the puzzle on the Analyze screen. */
		onanalyse: () => void;
		/** The player has the app offline. */
		offline?: boolean;
	}

	let { training, onanalyse, offline = false }: Props = $props();

	const puzzle = $derived(training.puzzle);
	const result = $derived(puzzle?.result ?? null);
	const kind = $derived(puzzle?.stage.kind ?? 'solving');
	const rating = $derived(training.state?.rating ?? null);
	const chosen = $derived(training.themes);
	/** The player has found a move, and there are more to find. */
	const isGoingOn = $derived(kind === 'solving' && (puzzle?.moves.length ?? 0) > 1);

	/** What happens now, in a few words, and what the player can do about it. */
	const verdict = $derived.by((): { title: string; text: string } => {
		const isWhite = training.side === 'w';
		const failed = m.training_counts_as_failed();
		switch (kind) {
			case 'solving':
				if (puzzle?.stage.kind === 'solving' && puzzle.stage.hint)
					return { title: m.training_hint_piece(), text: m.training_hint_counts() };
				if (isGoingOn) return { title: m.training_right(), text: m.training_right_go_on() };
				return {
					title: isWhite ? m.training_white_to_move() : m.training_black_to_move(),
					text: m.training_find_best()
				};
			case 'wrong': {
				const san = puzzle?.stage.kind === 'wrong' ? puzzle.stage.played.san : '';
				return { title: m.training_wrong({ move: inSentence(san) }), text: m.training_wrong_help() };
			}
			case 'solved':
				return result?.solved
					? { title: m.training_solved(), text: m.training_solved_in({ time: timeText(result.seconds) }) }
					: { title: m.training_found(), text: failed };
			case 'shown':
				return { title: m.training_shown(), text: failed };
		}
	});
	/** The themes would give the move away while there is still something to find. */
	const about = $derived.by(() => {
		if (!result || !training.isOver) return null;
		const themes = result.themes.map(themeName);
		const words = { rating: result.puzzleRating };
		return themes.length > 0
			? m.training_about({ ...words, themes: listed(themes) })
			: m.training_about_without_themes(words);
	});

	/** Those that were on the board. Once the puzzle is over, all of them. */
	const moves = $derived(
		puzzle ? movesOf(puzzle.start, training.isOver ? puzzle.moves : puzzle.moves.slice(0, training.at)) : []
	);

	/** What a screen reader is told: the last move, then what comes of it. */
	const spoken = $derived.by(() => {
		if (training.isOver && training.at < (puzzle?.moves.length ?? 0) && training.last)
			return sanToSpeech(training.last.san);
		const { hint, last } = training;
		const parts =
			kind === 'wrong'
				? [m.training_wrong({ move: sanToSpeech(last?.san ?? '') }), verdict.text]
				: [
						last ? m.common_sentence({ text: sanToSpeech(last.san) }) : '',
						m.common_sentence({ text: verdict.title }),
						hint ? m.training_hint_piece_spoken({ square: hint }) : '',
						verdict.text
					];
		return parts.filter(Boolean).join(' ');
	});
	const announcer = new Announcer(
		() => [puzzle?.number, training.fen, kind, training.hint].join(),
		() => spoken
	);
	// Who comes back to a puzzle has heard it.
	let announced = untrack(() => (result ? puzzle!.number : null));
	let counted = $state('');
	$effect(() => {
		// How the attempt counts is told once, after what decided it.
		if (!result || !rating || announced === puzzle!.number) return;
		announced = puzzle!.number;
		counted = spokenChange(result.change, rating.points);
	});

	let tab = $state('puzzle');
	let describing = $state(false);
	let heading = $state<HTMLElement>();
	let input = $state<HTMLElement>();
	/** The last move was typed, so the field for moves keeps the focus. */
	let isTyping = false;

	const focusHeading = () => heading?.focus({ preventScroll: true });
	// The keys of the board work from here, and a screen reader begins here.
	onMount(focusHeading);

	$effect(() => {
		// What the player has done since changes the numbers.
		void puzzle?.result;
		if (tab !== 'puzzle') void training.loadProgress();
	});

	async function act(action: Action) {
		await training.act(action);
		await tick();
		// The button that was pressed may have gone.
		if (document.activeElement !== document.body) return;
		const field = isTyping ? input?.querySelector('input') : null;
		if (field) field.focus();
		else focusHeading();
	}

	async function playTyped(uci: string) {
		isTyping = true;
		await training.play(uci);
		await tick();
		// The field goes with the last move, and the way on is the next puzzle.
		if (training.isOver) focusHeading();
	}

	const canAct = $derived(tab === 'puzzle' && puzzle !== null);
	const run = (action: Action, enabled: () => boolean) => ({
		run: () => void act(action),
		disabled: () => !canAct || !enabled()
	});
	const stepTo = (step: Step) => ({
		run: () => training.go(step),
		disabled: () => training.target(step) === null
	});
	offerActions({
		'first-move': stepTo('first'),
		'previous-move': stepTo('previous'),
		'next-move': stepTo('next'),
		'last-move': stepTo('last'),
		'puzzle-hint': run({ kind: 'hint' }, () => kind === 'solving'),
		'puzzle-retry': run({ kind: 'retry' }, () => kind === 'wrong'),
		'puzzle-solution': run({ kind: 'showSolution' }, () => !training.isOver),
		'puzzle-next': run({ kind: 'next' }, () => training.isOver),
		'describe-position': { run: () => (describing = true) }
	});
</script>

{#snippet board()}
	<PuzzleBoard {training} />
{/snippet}

{#snippet solution()}
	<Button
		variant="outline"
		aria-keyshortcuts={shortcuts.aria('puzzle-solution')}
		onclick={() => void act({ kind: 'showSolution' })}
	>
		{m.training_show_solution()}
	</Button>
{/snippet}

<!-- What the player can do. The way on is always the first button. -->
{#snippet answers()}
	<div class="grid grid-cols-pair gap-2">
		{#if kind === 'solving'}
			<Button
				variant="outline"
				title={m.training_hint_warning()}
				aria-keyshortcuts={shortcuts.aria('puzzle-hint')}
				onclick={() => void act({ kind: 'hint' })}
			>
				{m.training_hint()}
			</Button>
			{@render solution()}
		{:else if kind === 'wrong'}
			<Button aria-keyshortcuts={shortcuts.aria('puzzle-retry')} onclick={() => void act({ kind: 'retry' })}>
				{m.training_retry()}
			</Button>
			{@render solution()}
		{:else}
			<Button aria-keyshortcuts={shortcuts.aria('puzzle-next')} onclick={() => void act({ kind: 'next' })}>
				{m.training_next()}
			</Button>
			<Button variant="outline" onclick={onanalyse}>{m.review_analyze()}</Button>
		{/if}
	</div>
{/snippet}

{#snippet panel()}
	<Card.Root size="sm" class="min-h-min flex-1" data-board-keys>
		<Card.Header>
			<div class="flex flex-wrap items-start justify-between gap-2">
				<h1 bind:this={heading} tabindex="-1" class="text-xl font-bold outline-none">{m.training_title()}</h1>
				{#if rating}
					<p class="flex items-baseline gap-2 tabular-nums">
						<span class="text-sm text-muted-foreground">{m.training_rating()}</span>
						<span
							data-slot="puzzle-rating"
							class="text-xl font-bold"
							title={rating.isProvisional ? m.training_rating_provisional_help() : undefined}
						>
							{rating.isProvisional
								? m.training_rating_provisional({ rating: rating.points })
								: rating.points}
						</span>
					</p>
				{/if}
			</div>
			<p role="status" class="sr-only">{announcer.text}</p>
			<p role="status" class="sr-only">{counted}</p>
			{#if training.error}
				<p class="text-sm text-destructive" role="alert">{training.error}</p>
			{/if}
		</Card.Header>

		<Tabs.Root bind:value={tab} class="flex min-h-min flex-1 flex-col gap-3">
			<div class="px-(--card-spacing)">
				<Tabs.List class="w-full">
					<Tabs.Trigger value="puzzle">{m.training_tab_puzzle()}</Tabs.Trigger>
					<Tabs.Trigger value="themes">{m.training_tab_themes()}</Tabs.Trigger>
					<Tabs.Trigger value="progress">{m.training_tab_progress()}</Tabs.Trigger>
				</Tabs.List>
			</div>

			<Tabs.Content value="puzzle" class="flex min-h-min flex-1 flex-col gap-3 px-(--card-spacing)">
				<div class="grid gap-1 rounded-lg bg-muted p-3" data-slot="puzzle-verdict">
					<div class="flex flex-wrap items-baseline justify-between gap-x-2">
						<p class="text-base font-bold"><Sentence text={verdict.title} /></p>
						{#if result}
							<p class="text-base font-bold tabular-nums" data-slot="rating-change">
								{changeText(result.change)}
							</p>
						{/if}
					</div>
					<p class="text-sm">{verdict.text}</p>
				</div>
				{@render answers()}
				{#if moves.length > 0}
					<ol dir="ltr" class="flex flex-wrap gap-x-2 text-sm tabular-nums" aria-label={m.training_moves()}>
						{#each moves as text, i (i)}
							<li
								aria-current={i + 1 === training.at ? 'step' : undefined}
								class={i + 1 === training.at ? 'font-bold' : 'text-muted-foreground'}
							>
								<San {text} />
							</li>
						{/each}
					</ol>
				{/if}
				{#if about}
					<p class="text-sm text-muted-foreground">{about}</p>
				{/if}
			</Tabs.Content>

			<Tabs.Content value="themes" class="flex min-h-moves flex-1 flex-col">
				<ScrollArea class="min-h-moves flex-1 contain-size">
					<div class="relative px-(--card-spacing) pb-2">
						{#if training.progress}
							<ThemePicker
								themes={training.progress.themes}
								{chosen}
								onchoose={(themes) => void training.chooseThemes(themes)}
							/>
						{/if}
					</div>
				</ScrollArea>
			</Tabs.Content>

			<Tabs.Content value="progress" class="px-(--card-spacing)">
				{#if training.progress}<RatingProgress progress={training.progress} />{/if}
			</Tabs.Content>
		</Tabs.Root>

		{#if tab === 'puzzle'}
			<Card.Footer class="flex-col items-stretch gap-3">
				{#if training.isOver}
					<StepButtons analyze={training} />
					<Button
						variant="ghost"
						title={m.training_game_help()}
						disabled={offline}
						onclick={() => void training.openGame()}
					>
						{m.training_game()}
						<ArrowUpRightIcon data-icon="inline-end" class="rtl:-scale-x-100" />
					</Button>
				{:else}
					<p class="text-sm text-muted-foreground">
						{chosen.length === 0
							? m.training_all_themes()
							: chosen.length <= 3
								? listed(chosen.map(themeName))
								: m.training_themes_chosen({ count: chosen.length })}
					</p>
					<div bind:this={input}>
						<MoveInput
							isSecondary={kind === 'wrong'}
							fen={training.question}
							suggest={commands.suggestMoves}
							onplay={playTyped}
						/>
					</div>
				{/if}
			</Card.Footer>
		{/if}
	</Card.Root>
{/snippet}

<DescribeDialog bind:open={describing} fen={training.fen} />

<BoardScreen {board} {panel} panelLabel={m.training_title()} />
