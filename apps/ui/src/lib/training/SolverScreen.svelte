<!--
	@component
	A puzzle that the player solves in their own time (UF-05, UF-06): the board, how it goes, and what they can do. What
	belongs to one kind of puzzles only comes from outside.
-->
<script lang="ts" generics="State">
	import { tick, untrack, type Snippet } from 'svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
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
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { timeText } from './format.ts';
	import { MODES, type InTask, type Mode } from './mode.svelte.ts';
	import ModeHeading from './ModeHeading.svelte';
	import PuzzleBoard from './PuzzleBoard.svelte';
	import PuzzleMoves from './PuzzleMoves.svelte';
	import type { Action, Solver } from './solver.svelte.ts';

	interface Props {
		solver: Solver<State>;
		/** The kind of puzzles. */
		now: Mode;
		/** The puzzles belong to a task of the day. */
		inTask?: InTask | null;
		/** What the player has to find. */
		task: string;
		/** Goes on with the puzzle on the Analyze screen. */
		onanalyse: () => void;
		/** Beside the heading: how good the player is. */
		aside: Snippet;
		/** Under the heading: where the puzzle comes from. */
		origin?: string;
		/** Tabs beside that of the puzzle, whose content is `others`. */
		tabs?: readonly { value: string; label: string }[];
		others?: Snippet;
		/** The tab that is open. */
		tab?: string;
		/** What the attempt brought, beside how it went. */
		mark?: Snippet;
		/** What a screen reader is told once the attempt counts, after the move that decided it. */
		counted?: string;
		/** What there is to say about the puzzle once it is over. Before that it would give the move away. */
		about?: Snippet;
		/** What the player chose, as long as there is something to find. */
		choice?: string;
		/** The way to the game that the puzzle comes from, once it is over. */
		source: Snippet;
	}

	let {
		solver,
		now,
		inTask = null,
		task,
		onanalyse,
		aside,
		origin,
		tabs = [],
		others,
		tab = $bindable('puzzle'),
		mark,
		counted = '',
		about,
		choice,
		source
	}: Props = $props();

	const { board } = $derived(solver);
	const puzzle = $derived(board.puzzle);
	const result = $derived(puzzle?.result ?? null);
	const kind = $derived(puzzle?.stage.kind ?? 'solving');
	/** The player has found a move, and there are more to find. */
	const isGoingOn = $derived(kind === 'solving' && (puzzle?.moves.length ?? 0) > 1);

	/** What happens now, in a few words, and what the player can do about it. */
	const verdict = $derived.by((): { title: string; text: string } => {
		const isWhite = board.side === 'w';
		const failed = m.training_counts_as_failed();
		switch (kind) {
			case 'solving':
				if (puzzle?.stage.kind === 'solving' && puzzle.stage.hint)
					return { title: m.training_hint_piece(), text: m.training_hint_counts() };
				if (isGoingOn) return { title: m.training_right(), text: m.training_right_go_on() };
				return {
					title: isWhite ? m.training_white_to_move() : m.training_black_to_move(),
					text: task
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

	/** What a screen reader is told: the last move, then what comes of it. */
	const spoken = $derived.by(() => {
		if (board.isOver && board.at < (puzzle?.moves.length ?? 0) && board.last)
			return sanToSpeech(board.last.san);
		const { hint, last } = board;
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
		() => [puzzle?.number, board.fen, kind, board.hint].join(),
		() => spoken
	);
	// Who comes back to a puzzle has heard it.
	let heard = untrack(() => counted);
	let told = $state('');
	$effect(() => {
		if (counted === heard) return;
		heard = counted;
		told = counted;
	});

	let describing = $state(false);
	let heading = $state<ModeHeading>();
	let input = $state<HTMLElement>();
	/** The last move was typed, so the field for moves keeps the focus. */
	let isTyping = false;

	async function act(action: Action) {
		await solver.act(action);
		await tick();
		// The button that was pressed may have gone.
		if (document.activeElement !== document.body) return;
		const field = isTyping ? input?.querySelector('input') : null;
		if (field) field.focus();
		else heading?.focus();
	}

	async function playTyped(uci: string) {
		isTyping = true;
		await solver.play(uci);
		await tick();
		// The field goes with the last move, and the way on is the next puzzle.
		if (board.isOver) heading?.focus();
	}

	/** The last puzzle of a task leads to its result. */
	const isLast = $derived(inTask?.isFinished ?? false);
	const goOn = () => (isLast ? inTask?.onfinish() : void act({ kind: 'next' }));

	const canAct = $derived(tab === 'puzzle' && puzzle !== null);
	const run = (action: Action, enabled: () => boolean) => ({
		run: () => void act(action),
		disabled: () => !canAct || !enabled()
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
		'puzzle-hint': run({ kind: 'hint' }, () => kind === 'solving'),
		'puzzle-retry': run({ kind: 'retry' }, () => kind === 'wrong'),
		'puzzle-solution': run({ kind: 'showSolution' }, () => !board.isOver),
		'puzzle-next': { run: goOn, disabled: () => !canAct || !board.isOver },
		'describe-position': { run: () => (describing = true) }
	});
</script>

{#snippet position()}
	<PuzzleBoard {board} play={solver.play} onerror={(message) => (solver.error = message)} />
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
			<Button aria-keyshortcuts={shortcuts.aria('puzzle-next')} onclick={goOn}>
				{isLast ? m.today_finish() : m.training_next()}
			</Button>
			<Button variant="outline" onclick={onanalyse}>{m.review_analyze()}</Button>
		{/if}
	</div>
{/snippet}

{#snippet solving()}
	<div class="grid gap-1 rounded-lg bg-muted p-3" data-slot="puzzle-verdict">
		<div class="flex flex-wrap items-baseline justify-between gap-x-2">
			<p class="text-base font-bold"><Sentence text={verdict.title} /></p>
			{@render mark?.()}
		</div>
		<p class="text-sm">{verdict.text}</p>
	</div>
	{@render answers()}
	<PuzzleMoves {board} />
	{#if board.isOver}{@render about?.()}{/if}
{/snippet}

{#snippet panel()}
	<Card.Root size="sm" class="min-h-min flex-1" data-board-keys>
		<Card.Header>
			<div class="flex flex-wrap items-start justify-between gap-2">
				<ModeHeading bind:this={heading} {now} isFixed={inTask !== null} />
				{@render aside()}
			</div>
			{#if origin}<p class="text-sm wrap-anywhere text-muted-foreground">{origin}</p>{/if}
			<p role="status" class="sr-only">{announcer.text}</p>
			<p role="status" class="sr-only">{told}</p>
			{#if solver.error}
				<p class="text-sm text-destructive" role="alert">{solver.error}</p>
			{/if}
		</Card.Header>

		{#if tabs.length > 0}
			<Tabs.Root bind:value={tab} class="flex min-h-min flex-1 flex-col gap-3">
				<div class="px-(--card-spacing)">
					<Tabs.List class="w-full">
						<Tabs.Trigger value="puzzle">{m.training_tab_puzzle()}</Tabs.Trigger>
						{#each tabs as { value, label } (value)}
							<Tabs.Trigger {value}>{label}</Tabs.Trigger>
						{/each}
					</Tabs.List>
				</div>
				<Tabs.Content value="puzzle" class="flex min-h-min flex-1 flex-col gap-3 px-(--card-spacing)">
					{@render solving()}
				</Tabs.Content>
				{@render others?.()}
			</Tabs.Root>
		{:else}
			<div class="flex min-h-min flex-1 flex-col gap-3 px-(--card-spacing)">{@render solving()}</div>
		{/if}

		{#if tab === 'puzzle'}
			<Card.Footer class="flex-col items-stretch gap-3">
				{#if board.isOver}
					<StepButtons analyze={board} />
					{@render source()}
				{:else}
					{#if choice}<p class="text-sm text-muted-foreground">{choice}</p>{/if}
					<div bind:this={input}>
						<MoveInput
							isSecondary={kind === 'wrong'}
							fen={board.question}
							suggest={commands.suggestMoves}
							onplay={playTyped}
						/>
					</div>
				{/if}
			</Card.Footer>
		{/if}
	</Card.Root>
{/snippet}

<DescribeDialog bind:open={describing} fen={board.fen} />

<BoardScreen board={position} {panel} panelLabel={MODES[now]} />
