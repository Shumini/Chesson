<!--
	@component
	The review of a game (UF-03): the board with the marks of the moves, the graph of who was winning, the critical moments,
	and the moves. A move that wasn't played begins a side line, and "Back to game" leads back to where the player left.
-->
<script lang="ts">
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import ArrowUpRightIcon from '@lucide/svelte/icons/arrow-up-right';
	import ChevronsRightIcon from '@lucide/svelte/icons/chevrons-right';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import SwordsIcon from '@lucide/svelte/icons/swords';
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import type { DrawShape } from '@lichess-org/chessground/draw';
	import { onMount, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { changeAnalysis } from '#lib/analyze/actions.ts';
	import type { Step } from '#lib/analyze/analyze.svelte.ts';
	import { Announcer } from '#lib/analyze/announcer.svelte.ts';
	import { arrowsOf } from '#lib/analyze/arrows.ts';
	import EngineLines from '#lib/analyze/EngineLines.svelte';
	import EnginePanel from '#lib/analyze/EnginePanel.svelte';
	import EvalBar from '#lib/analyze/EvalBar.svelte';
	import LastWords from '#lib/analyze/LastWords.svelte';
	import { numbered } from '#lib/analyze/move-rows.ts';
	import MoveTree from '#lib/analyze/MoveTree.svelte';
	import StepButtons from '#lib/analyze/StepButtons.svelte';
	import StudyBoard from '#lib/analyze/StudyBoard.svelte';
	import { commands } from '#lib/bindings.ts';
	import { boardSvg, svgToPng } from '#lib/board/picture.ts';
	import DescribeDialog from '#lib/chess/DescribeDialog.svelte';
	import { isSquare } from '#lib/chess/fen.ts';
	import San from '#lib/chess/San.svelte';
	import Sentence from '#lib/chess/Sentence.svelte';
	import { inSentence } from '#lib/chess/sentence.ts';
	import { copyText } from '#lib/clipboard.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { formatDate, RESULTS } from '#lib/library/format.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import EmptyScreen from '#lib/shell/EmptyScreen.svelte';
	import BoardMark from './BoardMark.svelte';
	import type { DeepChoice } from './depth.ts';
	import EvaluationGraph from './EvaluationGraph.svelte';
	import { isAboutBest } from './explain.ts';
	import { LABELS } from './labels.ts';
	import type { Review } from './review.svelte.ts';
	import ReviewDepth from './ReviewDepth.svelte';
	import ReviewDialog from './ReviewDialog.svelte';
	import ReviewRecap from './ReviewRecap.svelte';
	import ReviewSummary from './ReviewSummary.svelte';
	import Seal from './Seal.svelte';

	interface Props {
		review: Review;
		/** Goes on with the game on the Analyze screen, at the move that is on the board. */
		onanalyse: () => void;
	}

	let { review, onanalyse }: Props = $props();

	const { board } = $derived(review);
	const game = $derived(review.game);
	const report = $derived(review.report);
	const current = $derived(board.current);
	const view = $derived(remembered.engine);
	const kind = $derived(review.kinds.get(current.id));
	const square = $derived(current.uci.slice(2, 4));
	/** Whether the summary leads to moves. If not, the keyboard has to scroll it in another way. */
	const hasLinks = $derived(!!report && (report.moments.length > 0 || report.leavesTheoryAt !== null));
	/** What was better, and why. The reason can name the better move itself. */
	const explanation = $derived.by(() => {
		if (review.insteadOf !== null)
			return m.review_instead_of({ move: inSentence(review.nameOf(review.insteadOf)) });
		if (!review.isInGame) return m.review_side_line();
		const why = review.explanationAt(review.ply, inSentence);
		const better = review.better && inSentence(review.better.san);
		const reason = review.position?.played?.explanation;
		if (better === null || (reason && isAboutBest(reason))) return why;
		return [m.review_better_was({ move: better }), why].filter(Boolean).join(' ');
	});

	/** The live engine thinks about what the review doesn't know: side lines and threats. */
	const isLive = $derived(board.threat || !review.isInGame);

	const name = (side: 'white' | 'black') =>
		!game || game[side] === '?' ? m.games_unknown_player() : game[side];
	const title = $derived(m.review_players({ white: name('white'), black: name('black') }));
	const about = $derived(
		game
			? joined(
					[
						RESULTS[game.result] ?? m.games_no_result(),
						game.playedOn ? formatDate(game.playedOn) : ''
					].filter(Boolean)
				)
			: ''
	);

	let tab = $state('moves');
	let error = $state<string | null>(null);
	let menu = $state.raw<{ id: number; anchor: HTMLElement } | null>(null);
	let menuOpen = $state(false);
	let describing = $state(false);
	/** The window in which the player chooses how deep the engine goes. */
	let choosing = $state(false);
	let choices = $state.raw<DeepChoice[]>([]);
	let boardBox = $state<HTMLElement>();
	let heading = $state<HTMLElement>();

	/** At a move that could have been better: what it leads to, and on top of that the better one. */
	const shapes: DrawShape[] = $derived.by(() => {
		if (!view.arrows) return [];
		if (isLive) return view.on ? arrowsOf(board.news?.lines ?? [], board.threat) : [];
		const { better, consequence } = review;
		return better ? [...consequence, ...arrowsOf([{ first: better.uci }], false)] : [];
	});

	const announcer = new Announcer(
		() => current.fen,
		() => review.spoken
	);

	onMount(() => void review.watch());
	// The keys of the board work from here, and a screen reader begins with the names of the players.
	const focusHeading = () => heading?.focus({ preventScroll: true });
	$effect(() => {
		if (!untrack(() => review.isRecapOpen)) focusHeading();
	});

	/** In the game, the bar shows what the review found, so the engine can look for the threat at once. */
	const think = () => board.think(review.isInGame);

	const question = $derived(
		view.on && isLive ? [current.id, current.fen, view.lines, board.threat].join() : null
	);
	$effect(() => {
		const isAsked = question !== null;
		untrack(() => void (isAsked ? think() : board.stop()));
	});
	$effect(() => () => void board.stop());

	async function orTell(command: () => Promise<unknown>) {
		try {
			await command();
		} catch (e) {
			toast.error(messageOf(e));
		}
	}

	async function chooseDepth() {
		choices = await commands.deepReviewChoices();
		choosing = true;
	}

	// It comes minutes after the player asked for it.
	let deepened = untrack(() => review.deepened);
	$effect(() => {
		if (review.deepened > deepened) toast.success(m.review_deeper_ready());
		deepened = review.deepened;
	});

	let wasReviewing = false;
	$effect(() => {
		const isDone = report?.status.kind === 'done';
		if (isDone && wasReviewing) untrack(() => announcer.say(m.review_ready()));
		wasReviewing = report?.status.kind === 'reviewing';
	});

	function flip() {
		board.orientation = board.orientation === 'w' ? 'b' : 'w';
		announcer.say(board.orientation === 'w' ? m.analysis_flipped_white() : m.analysis_flipped_black());
	}

	function showThreat() {
		board.threat = !board.threat;
		if (board.threat && !view.on) remembered.engine = { ...view, on: true };
	}

	function backToGame() {
		review.backToGame();
		announcer.say(m.review_backed({ move: review.spoken }));
		// The button goes.
		focusHeading();
	}

	async function showBest() {
		try {
			await review.showBest();
			// The button goes, as in `backToGame`.
			focusHeading();
		} catch (e) {
			toast.error(messageOf(e));
		}
	}

	const toggleArrows = () => (remembered.engine = { ...view, arrows: !view.arrows });

	function nextMistake() {
		if (review.nextMistake !== null) review.goTo(review.nextMistake);
	}

	async function undo() {
		if (await changeAnalysis(board, { kind: 'undo' }))
			announcer.say(m.analysis_undone({ move: review.spoken }));
	}

	const copyFen = () =>
		copyText(async () => current.fen, m.analysis_fen_copied(), m.analysis_fen_not_copied());
	const copyPgn = () => copyText(commands.reviewPgn, m.review_pgn_copied(), m.review_pgn_not_copied());

	async function savePicture(kind: 'png' | 'svg') {
		const element = boardBox?.querySelector('[data-slot="chessboard"]');
		if (!element) return;
		const { fen, uci } = current;
		const lastMove = uci ? { from: uci.slice(0, 2), to: uci.slice(2, 4) } : null;
		try {
			const svg = await boardSvg({ fen, orientation: board.orientation, lastMove, shapes }, element);
			const bytes = kind === 'png' ? await svgToPng(svg) : new TextEncoder().encode(svg);
			const file = m.review_picture_name({
				white: name('white'),
				black: name('black'),
				move: numbered(board.moves, current) || m.review_graph_start()
			});
			if (await commands.savePicture(kind, file, Array.from(bytes))) toast.success(m.review_picture_saved());
		} catch (e) {
			toast.error(messageOf(e));
		}
	}

	const stepTo = (step: Step) => ({
		run: () => board.go(step),
		disabled: () => board.target(step) === null
	});

	offerActions({
		'first-move': stepTo('first'),
		'previous-move': stepTo('previous'),
		'next-move': stepTo('next'),
		'last-move': stepTo('last'),
		'previous-line': stepTo('lineAbove'),
		'next-line': stepTo('lineBelow'),
		'next-mistake': { run: nextMistake, disabled: () => review.nextMistake === null },
		'best-move': { run: () => void showBest(), disabled: () => review.bestInstead === null },
		'back-to-game': { run: backToGame, disabled: () => review.isInGame },
		'undo-move': { run: () => void undo(), disabled: () => !board.study.canUndo },
		'flip-board': { run: flip },
		'toggle-engine': { run: () => (remembered.engine = { ...view, on: !view.on }) },
		'show-threat': { run: showThreat },
		'toggle-arrows': { run: toggleArrows },
		'copy-fen': { run: () => void copyFen() },
		'copy-pgn': { run: () => void copyPgn() },
		'save-board-png': { run: () => void savePicture('png') },
		'save-board-svg': { run: () => void savePicture('svg') },
		'describe-position': { run: () => (describing = true) }
	});
</script>

{#snippet boardView()}
	<div bind:this={boardBox} class="relative">
		<StudyBoard analyze={board} {shapes} bind:error />
		{#if kind && isSquare(square)}
			<BoardMark {kind} {square} orientation={board.orientation} />
		{/if}
	</div>
{/snippet}

{#snippet bar()}
	<EvalBar evaluation={review.evaluation} orientation={board.orientation} />
{/snippet}

{#snippet progress()}
	{#if report?.status.kind === 'reviewing'}
		<div class="grid gap-1 text-sm">
			<Progress max={report.of} value={report.done} aria-label={m.review_progress_label()} />
			<p class="text-muted-foreground tabular-nums">
				{m.review_progress({ done: report.done, count: report.of })}
			</p>
		</div>
	{:else if report?.status.kind === 'stopped'}
		<div role="alert" class="grid justify-items-start gap-2 text-sm">
			<div>
				<p class="font-medium text-destructive">{m.review_stopped()}</p>
				<p class="text-muted-foreground">{report.status.reason}</p>
			</div>
			<LastWords lines={report.status.lastWords} />
			<Button variant="outline" onclick={() => void review.retry()}>{m.engine_try_again()}</Button>
		</div>
	{/if}
{/snippet}

<!-- What was played, how good it was, what was better and why. There is always room for three lines of it, so that what is
     below stays where it is from move to move. -->
{#snippet verdict()}
	<div class="grid grid-cols-1 gap-1 rounded-lg bg-muted p-3">
		<div class="flex min-h-9 items-center gap-2">
			{#if kind}<Seal {kind} class="size-9" />{/if}
			<p class="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 text-base font-bold tabular-nums">
				<span dir="ltr">
					<San text={review.isInGame ? review.nameOf(review.ply) : numbered(board.moves, current)} />
				</span>
				{#if kind}<span>{LABELS[kind]}</span>{/if}
			</p>
		</div>
		<p class="min-h-16 text-sm" data-slot="explanation">
			{#if explanation}<Sentence text={explanation} />{/if}
		</p>
	</div>
{/snippet}

<!-- What the player can do about the move on the board. The buttons are always in the same places. -->
{#snippet answers()}
	<div class="grid grid-cols-2 gap-2">
		{#if review.isInGame}
			<Button
				variant="outline"
				aria-keyshortcuts={shortcuts.aria('best-move')}
				disabled={review.bestInstead === null}
				onclick={showBest}
			>
				<Seal kind="best" />
				{m.review_best_move()}
			</Button>
		{:else}
			<Button aria-keyshortcuts={shortcuts.aria('back-to-game')} onclick={backToGame}>
				<Undo2Icon data-icon="inline-start" class="rtl:-scale-x-100" />
				{m.review_back()}
			</Button>
		{/if}
		<Button
			variant="outline"
			aria-keyshortcuts={shortcuts.aria('next-mistake')}
			disabled={review.nextMistake === null}
			onclick={nextMistake}
		>
			{m.review_next_mistake()}
			<ChevronsRightIcon data-icon="inline-end" class="text-move-blunder rtl:-scale-x-100" />
		</Button>
	</div>
{/snippet}

{#snippet lines()}
	{#if isLive}
		<EnginePanel
			news={board.news}
			{view}
			threat={board.threat}
			nothingToFind={board.nothingToFind}
			error={board.engineError}
			onview={(view) => (remembered.engine = view)}
			onthreat={(threat) => (board.threat = threat)}
			onretry={() => void think()}
		/>
	{:else}
		<div class="flex items-start gap-2">
			<div class="min-w-0 flex-1">
				<EngineLines
					label={m.review_best_line()}
					lines={(review.position?.lines ?? []).slice(0, 1)}
					room={1}
				/>
			</div>
			<Button
				variant="ghost"
				size="icon-xs"
				aria-pressed={false}
				aria-label={m.engine_threat()}
				title={m.engine_threat()}
				aria-keyshortcuts={shortcuts.aria('show-threat')}
				onclick={showThreat}
			>
				<SwordsIcon />
			</Button>
		</div>
	{/if}
{/snippet}

{#snippet panel()}
	<Card.Root size="sm" class="min-h-min flex-1" data-board-keys>
		<Card.Header>
			<div class="flex flex-wrap items-start gap-2">
				<Button
					variant="ghost"
					size="icon-xs"
					href="/history"
					aria-label={m.review_all_games()}
					title={m.review_all_games()}
				>
					<ArrowLeftIcon class="rtl:-scale-x-100" />
				</Button>
				<div class="min-w-32 flex-1">
					<h1
						bind:this={heading}
						tabindex="-1"
						dir="auto"
						class="text-base font-bold wrap-break-word outline-none"
					>
						{title}
					</h1>
					<p class="text-sm text-muted-foreground tabular-nums">{about}</p>
				</div>
				{#if report && report.of > 1}
					<ReviewDepth
						{report}
						job={jobs.reviews}
						onshow={(pass) => void orTell(() => commands.showReview(pass))}
						ondeeper={() => void orTell(chooseDepth)}
						oncancel={() => void orTell(() => commands.cancelDeepReview(report.game))}
						onjobs={jobs.show}
					/>
				{/if}
			</div>
			<p role="status" class="sr-only">{announcer.text}</p>
			{#if error}
				<p class="text-destructive" role="alert">{error}</p>
			{/if}
		</Card.Header>

		<Card.Content class="grid grid-cols-1 gap-2">
			{@render progress()}
			{@render verdict()}
			{@render answers()}
		</Card.Content>

		<Tabs.Root bind:value={tab} class="flex min-h-min flex-1 flex-col gap-2">
			<div class="px-(--card-spacing)">
				<Tabs.List class="w-full">
					<Tabs.Trigger value="moves">{m.analysis_moves()}</Tabs.Trigger>
					<Tabs.Trigger value="summary">{m.review_summary()}</Tabs.Trigger>
				</Tabs.List>
			</div>
			<Tabs.Content value="summary" class="flex min-h-moves flex-col">
				<ScrollArea
					class="min-h-moves flex-1 contain-size"
					viewportLabel={hasLinks ? undefined : m.review_summary()}
				>
					<!-- What only screen readers read is placed within it, or it would make the card longer. -->
					<div class="relative px-(--card-spacing) pb-2">
						{#if game && report}
							<ReviewSummary
								{game}
								{report}
								ply={review.isInGame ? review.ply : -1}
								nameOf={(ply) => review.nameOf(ply)}
								textOf={(moment) => review.momentAt(moment)}
								onselect={review.goTo}
							/>
						{/if}
					</div>
				</ScrollArea>
			</Tabs.Content>
			<Tabs.Content value="moves" class="flex min-h-min flex-col gap-2 px-(--card-spacing)">
				{@render lines()}
				<Separator />
				<MoveTree
					study={board.study}
					at={board.at}
					kinds={review.kinds}
					onselect={(id) => (board.at = id)}
					onactions={(id, anchor) => {
						menu = { id, anchor };
						menuOpen = true;
					}}
				/>
			</Tabs.Content>
		</Tabs.Root>

		<div class="px-(--card-spacing)">
			{#if report && report.of > 1}
				<EvaluationGraph
					{report}
					ply={review.ply}
					nameOf={(ply) => review.nameOf(ply)}
					onselect={review.goTo}
				/>
			{:else if report}
				<p class="text-muted-foreground">{m.review_no_moves()}</p>
			{/if}
		</div>

		<Card.Footer class="flex-wrap gap-2">
			<div class="flex-1">
				<StepButtons analyze={board} />
			</div>
			<div class="flex flex-wrap pointer-coarse:gap-2">
				<Button
					variant="ghost"
					size="icon"
					class={view.arrows ? 'bg-muted ring-1 ring-input' : 'text-muted-foreground'}
					aria-pressed={view.arrows}
					aria-label={m.engine_arrows()}
					title={m.engine_arrows()}
					aria-keyshortcuts={shortcuts.aria('toggle-arrows')}
					onclick={toggleArrows}
				>
					<ArrowUpRightIcon />
				</Button>
				<Button
					variant="ghost"
					size="icon"
					aria-label={m.analysis_flip()}
					title={m.analysis_flip()}
					aria-keyshortcuts={shortcuts.aria('flip-board')}
					onclick={flip}
				>
					<FlipVerticalIcon />
				</Button>
				<Button
					variant="ghost"
					size="icon"
					aria-label={m.analysis_more()}
					title={m.analysis_more()}
					aria-haspopup="menu"
					aria-expanded={menuOpen}
					onclick={(event) => {
						menu = { id: current.id, anchor: event.currentTarget };
						menuOpen = true;
					}}
				>
					<EllipsisIcon />
				</Button>
			</div>
		</Card.Footer>
	</Card.Root>
{/snippet}

<DropdownMenu.Root bind:open={menuOpen}>
	{#if menu && board.moves.has(menu.id)}
		{@const move = board.moves.get(menu.id)!}
		{@const anchor = menu.anchor}
		<DropdownMenu.Content
			class="w-auto"
			align="end"
			customAnchor={anchor}
			onCloseAutoFocus={(event) => {
				event.preventDefault();
				anchor.focus();
			}}
		>
			<!-- The moves of the game stay as they are. -->
			{#if !review.line.includes(move.id)}
				<DropdownMenu.Label dir="auto">
					{m.analysis_move_actions({ move: numbered(board.moves, move) })}
				</DropdownMenu.Label>
				<DropdownMenu.Item
					variant="destructive"
					onSelect={() => void changeAnalysis(board, { kind: 'delete', id: move.id })}
				>
					{m.analysis_delete_from_here()}
				</DropdownMenu.Item>
				<DropdownMenu.Separator />
			{/if}
			<DropdownMenu.Item onSelect={() => void copyPgn()}>{m.review_copy_pgn()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => void copyFen()}>{m.analysis_copy_fen()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => void savePicture('png')}>{m.review_save_png()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => void savePicture('svg')}>{m.review_save_svg()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => (describing = true)}>
				{m.action_describe_position()}
			</DropdownMenu.Item>
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={onanalyse}>{m.games_analyze()}</DropdownMenu.Item>
		</DropdownMenu.Content>
	{/if}
</DropdownMenu.Root>

{#if game && report}
	<ReviewRecap {game} {report} bind:open={review.isRecapOpen} onclosed={focusHeading} />
{/if}

<DescribeDialog bind:open={describing} fen={current.fen} />

{#if report}
	<ReviewDialog
		bind:open={choosing}
		title={m.review_deeper_title()}
		about={m.review_deeper_about()}
		none={m.review_deeper_none()}
		{choices}
		onstart={async (effort) => effort && commands.requestDeepReview(report.game, effort)}
	/>
{/if}

{#if review.error !== null}
	<EmptyScreen title={m.review_not_opened()} text={review.error}>
		{#snippet actions()}
			<Button size="lg" href="/history">{m.review_all_games()}</Button>
		{/snippet}
	</EmptyScreen>
{:else if review.isOpen}
	<BoardScreen board={boardView} {bar} {panel} panelLabel={m.analysis_game()} />
{:else}
	<EmptyScreen {title} text={m.review_loading()} />
{/if}
