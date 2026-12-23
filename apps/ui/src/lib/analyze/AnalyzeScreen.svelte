<!--
	@component
	The Analyze screen (UF-10): the board with its evaluation bar, what the engine finds, and the moves with their side
	lines. The position editor takes the place of all that while it is open.
-->
<script lang="ts">
	import ChevronFirstIcon from '@lucide/svelte/icons/chevron-first';
	import ChevronLastIcon from '@lucide/svelte/icons/chevron-last';
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import { onMount, tick, untrack, type Snippet } from 'svelte';
	import { toast } from 'svelte-sonner';
	import Keys from '#lib/actions/Keys.svelte';
	import { offerActions } from '#lib/actions/registry.svelte.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { commands, type MoveDto_Serialize as Move } from '#lib/bindings.ts';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import MoveInput from '#lib/board/MoveInput.svelte';
	import { toUci, type PromotionRole } from '#lib/board/moves.ts';
	import { sideToMove, type Square } from '#lib/chess/fen.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import BoardScreen from '#lib/layout/BoardScreen.svelte';
	import { messagePlace } from '#lib/layout/messages.svelte.ts';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { sounds } from '#lib/sounds/sounds.svelte.ts';
	import { changeAnalysis } from './actions.ts';
	import type { Analyze, Change, Step } from './analyze.svelte.ts';
	import { arrowsOf } from './arrows.ts';
	import CommentEditor from './CommentEditor.svelte';
	import EnginePanel from './EnginePanel.svelte';
	import EvalBar from './EvalBar.svelte';
	import { isInSideLine, numbered, spoken } from './move-rows.ts';
	import MoveTree from './MoveTree.svelte';
	import SetupBoard from './SetupBoard.svelte';
	import SetupPanel from './SetupPanel.svelte';
	import { Setup } from './setup.svelte.ts';

	interface Props {
		analyze: Analyze;
		/** Ways to a game, shown while there is nothing on the board. */
		start?: Snippet;
	}

	let { analyze, start }: Props = $props();

	const current = $derived(analyze.current);
	const view = $derived(remembered.engine);
	const isOver = $derived(current.status !== 'ongoing');
	const title = $derived(
		analyze.study.white && analyze.study.black
			? m.analysis_between({ white: analyze.study.white, black: analyze.study.black })
			: m.analysis_title()
	);

	let setup = $state.raw<Setup | null>(null);
	/** The move whose actions are open, and where. */
	let menu = $state.raw<{ id: number; anchor: HTMLElement } | null>(null);
	let menuOpen = $state(false);
	/** Why a move could not be played, or the legal ones not be read. */
	let error = $state<string | null>(null);
	// Legal moves are kept with their position, so that a late answer is never shown.
	let legal = $state.raw<{ fen: string; moves: Move[] } | null>(null);
	let announcement = $state('');

	const dests = $derived(legal?.fen === current.fen ? legal.moves : []);
	const lastMove = $derived(
		current.uci ? { from: current.uci.slice(0, 2), to: current.uci.slice(2, 4) } : null
	);
	const lines = $derived(analyze.news?.lines ?? []);
	const shapes = $derived(view.on && view.arrows ? arrowsOf(lines, analyze.threat) : []);

	/** The line above the moves: the result, or whose turn it is. */
	const status = $derived.by(() => {
		const isWhite = sideToMove(current.fen) === 'w';
		switch (current.status) {
			case 'checkmate':
				return isWhite ? m.analysis_checkmate_black_wins() : m.analysis_checkmate_white_wins();
			case 'stalemate':
				return m.analysis_stalemate();
			case 'insufficientMaterial':
				return m.analysis_insufficient_material();
			case 'ongoing':
				if (current.isCheck)
					return isWhite ? m.analysis_check_white_to_move() : m.analysis_check_black_to_move();
				return isWhite ? m.analysis_white_to_move() : m.analysis_black_to_move();
		}
	});

	onMount(() => void analyze.watch());

	$effect(() => {
		const { fen } = current;
		commands
			.legalMoves(fen)
			.then((moves) => {
				if (fen === current.fen) legal = { fen, moves };
			})
			.catch((e: unknown) => (error = messageOf(e)));
	});

	/** What the engine is to think about. Other changes, such as a comment, don't disturb it. */
	const question = $derived(
		view.on && !setup ? [current.id, current.fen, view.lines, analyze.threat].join() : null
	);
	$effect(() => {
		const isAsked = question !== null;
		untrack(() => void (isAsked ? analyze.think() : analyze.stop()));
	});
	$effect(() => () => {
		void analyze.stop();
		analyze.commentOn = null;
	});

	$effect(() => analyze.keepPlace());

	/** Where the player was before, or `null` while the analysis is not there yet. */
	let before = untrack(() => (analyze.isLoaded ? current.id : null));
	$effect(() => {
		const { id, parent, san, isCheck } = current;
		// A move that was played, or one step forward. Jumps and steps back are silent.
		if (parent !== null && parent === before) untrack(() => sounds.playMove({ san, isCheck }));
		before = analyze.isLoaded ? id : null;
	});

	/** The position that a screen reader was told about last. */
	let told = untrack(() => current.fen);
	let telling: ReturnType<typeof setTimeout> | undefined;

	/** Speaks through the status region. Clearing it first makes a repeated message heard again. */
	function say(text: string) {
		clearTimeout(telling);
		announcement = '';
		void tick().then(() => (announcement = text));
	}

	// Who goes through the moves quickly hears only where they stop.
	$effect(() => {
		if (current.fen === told) return;
		const text = spoken(analyze.moves, current);
		told = current.fen;
		clearTimeout(telling);
		telling = setTimeout(() => say(text), 200);
	});
	$effect(() => () => clearTimeout(telling));

	let heading = $state<HTMLElement>();
	let beginning = $state<HTMLElement>();
	$effect.pre(() => {
		// The button of the game that was opened goes. The names of the players take the focus, and are read out.
		if (!analyze.isBlank && beginning?.contains(document.activeElement))
			void tick().then(() => heading?.focus());
	});

	const change = (change: Change) => changeAnalysis(analyze, change);

	async function play(uciOrSan: string) {
		await analyze.change({ kind: 'play', uciOrSan });
		error = null;
	}

	const onBoardMove = (orig: Square, dest: Square, promotion?: PromotionRole) =>
		play(toUci(orig, dest, promotion)).catch((e: unknown) => (error = messageOf(e)));

	async function undo() {
		if (await change({ kind: 'undo' }))
			say(m.analysis_undone({ move: spoken(analyze.moves, analyze.current) }));
	}

	function flip() {
		analyze.orientation = analyze.orientation === 'w' ? 'b' : 'w';
		say(analyze.orientation === 'w' ? m.analysis_flipped_white() : m.analysis_flipped_black());
	}

	async function copy(text: () => Promise<string>, done: string, failed: string) {
		try {
			await navigator.clipboard.writeText(await text());
			toast.success(done);
		} catch {
			toast.error(failed);
		}
	}

	const copyFen = () => copy(async () => current.fen, m.analysis_fen_copied(), m.analysis_fen_not_copied());
	const copyPgn = () => copy(commands.studyPgn, m.analysis_pgn_copied(), m.analysis_pgn_not_copied());

	async function save() {
		try {
			await analyze.save();
			toast.success(m.analysis_saved_in_games());
		} catch (e) {
			toast.error(messageOf(e));
		}
	}

	function openSetup() {
		const editor = new Setup();
		void editor.read(current.fen);
		setup = editor;
	}

	async function analyseSetup(fen: string) {
		if (await change({ kind: 'load', text: fen })) setup = null;
	}

	/** A FEN or a PGN can be pasted anywhere (FR-ANA-04), also in the field for moves, but no other text field. */
	function onPaste(event: ClipboardEvent) {
		const target = event.target instanceof Element ? event.target : null;
		if (event.defaultPrevented || target?.closest('[role="dialog"]')) return;
		const text = event.clipboardData?.getData('text/plain').trim() ?? '';
		const isTyping = target?.closest('input, textarea, [contenteditable]');
		// No move has a space in it.
		const isMove = !/\s/.test(text);
		if (text === '' || (isTyping && (isMove || !target?.closest('[data-slot="move-input"]')))) return;
		event.preventDefault();
		if (setup) void setup.read(text);
		else void change({ kind: 'load', text });
	}

	const stepTo = (step: Step) => ({
		run: () => analyze.go(step),
		disabled: () => setup !== null || analyze.target(step) === null
	});
	const isEditing = () => setup !== null;

	offerActions({
		'first-move': stepTo('first'),
		'previous-move': stepTo('previous'),
		'next-move': stepTo('next'),
		'last-move': stepTo('last'),
		'previous-line': stepTo('lineAbove'),
		'next-line': stepTo('lineBelow'),
		'undo-move': { run: () => void undo(), disabled: () => isEditing() || !analyze.study.canUndo },
		'flip-board': { run: flip },
		'toggle-engine': { run: () => (remembered.engine = { ...view, on: !view.on }), disabled: isEditing },
		'show-threat': {
			run: () => (analyze.threat = !analyze.threat),
			disabled: () => isEditing() || !view.on
		},
		'set-up': { run: openSetup, disabled: isEditing },
		'reset-board': {
			run: () => void change({ kind: 'clear' }),
			disabled: () => isEditing() || analyze.isBlank
		},
		'save-analysis': {
			run: () => void save(),
			disabled: () => isEditing() || analyze.isBlank || analyze.study.isSaved
		},
		'copy-fen': { run: () => void copyFen(), disabled: isEditing },
		'copy-pgn': { run: () => void copyPgn(), disabled: isEditing }
	});

	const STEPS = [
		['first', 'first-move', m.analysis_first(), ChevronFirstIcon],
		['previous', 'previous-move', m.analysis_previous(), ChevronLeftIcon],
		['next', 'next-move', m.analysis_next(), ChevronRightIcon],
		['last', 'last-move', m.analysis_last(), ChevronLastIcon]
	] as const;
</script>

<svelte:window onpaste={onPaste} />

{#snippet editorBoard()}
	{#if setup}<SetupBoard {setup} orientation={analyze.orientation} />{/if}
{/snippet}

{#snippet editor()}
	{#if setup}
		<SetupPanel {setup} ondone={(fen) => void analyseSetup(fen)} oncancel={() => (setup = null)} />
	{/if}
{/snippet}

{#snippet board()}
	<Chessboard
		fen={current.fen}
		orientation={analyze.orientation}
		{dests}
		{lastMove}
		{shapes}
		check={current.isCheck}
		viewOnly={isOver || !analyze.isLoaded}
		onmove={onBoardMove}
	/>
{/snippet}

{#snippet bar()}
	<EvalBar evaluation={analyze.evaluation} orientation={analyze.orientation} />
{/snippet}

{#snippet panel()}
	<Card.Root size="sm" class="min-h-min flex-1">
		<Card.Header>
			<h1
				bind:this={heading}
				tabindex="-1"
				dir="auto"
				class="text-xl font-semibold wrap-break-word outline-none"
			>
				{title}
			</h1>
			<!-- One live region: the move in words, for screen readers only, and what everyone sees. -->
			<p role="status" aria-live="polite">
				<span class="sr-only">{announcement}</span>
				<span aria-hidden="true">{status}</span>
			</p>
			{#if error}
				<p class="text-destructive" role="alert">{error}</p>
			{/if}
		</Card.Header>

		<Card.Content>
			<EnginePanel
				news={analyze.news}
				{view}
				threat={analyze.threat}
				nothingToFind={analyze.nothingToFind}
				error={analyze.engineError}
				onview={(view) => (remembered.engine = view)}
				onthreat={(threat) => (analyze.threat = threat)}
				onretry={() => void analyze.think()}
			/>
		</Card.Content>

		<Separator />

		<Card.Content class="min-h-min flex-1">
			{#if analyze.study.moves.length === 1 && !current.comment}
				{#if analyze.isBlank && start}
					<div bind:this={beginning}>{@render start()}</div>
				{/if}
				<p class="text-muted-foreground">
					{#each m.analysis_how_to_start.parts() as part, i (i)}
						{#if part.type === 'text'}{part.value}{:else if part.type === 'markup-standalone'}<Keys
								keys={shortcuts.keys(part.name === 'commands' ? 'show-commands' : 'show-shortcuts') ?? []}
							/>{/if}
					{/each}
				</p>
			{:else}
				<MoveTree
					study={analyze.study}
					at={analyze.at}
					onselect={(id) => (analyze.at = id)}
					onactions={(id, anchor) => {
						menu = { id, anchor };
						menuOpen = true;
					}}
				/>
			{/if}
		</Card.Content>

		<Separator />

		<Card.Content {@attach messagePlace.keepOff}>
			{#if analyze.commentOn !== null && analyze.moves.has(analyze.commentOn)}
				{@const move = analyze.moves.get(analyze.commentOn)!}
				{#key analyze.commentOn}
					<CommentEditor
						about={numbered(analyze.moves, move)}
						comment={move.comment}
						onsave={async (text) => {
							if (await change({ kind: 'comment', id: move.id, text })) analyze.commentOn = null;
						}}
						oncancel={() => (analyze.commentOn = null)}
					/>
				{/key}
			{:else}
				<MoveInput
					fen={current.fen}
					suggest={commands.suggestMoves}
					onplay={play}
					disabled={isOver || !analyze.isLoaded}
				/>
			{/if}
		</Card.Content>

		<Separator />

		<Card.Footer class="flex-col items-stretch gap-3">
			<!-- The game goes to the right in every language, as in the move list. -->
			<div dir="ltr" class="flex flex-wrap gap-1 pointer-coarse:gap-2">
				{#each STEPS as [step, action, label, Icon] (step)}
					<Button
						variant="outline"
						class="flex-1 px-0"
						aria-label={label}
						title={label}
						aria-keyshortcuts={shortcuts.aria(action)}
						disabled={analyze.target(step) === null}
						onclick={() => analyze.go(step)}
					>
						<Icon />
					</Button>
				{/each}
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<Button variant="outline" onclick={openSetup}>{m.analysis_set_up()}</Button>
				<Button
					variant="outline"
					disabled={analyze.isBlank || analyze.study.isSaved}
					aria-keyshortcuts={shortcuts.aria('save-analysis')}
					onclick={() => void save()}
				>
					{analyze.study.isSaved ? m.analysis_saved() : m.analysis_save()}
				</Button>
				<div class="ms-auto flex flex-wrap pointer-coarse:gap-2">
					<Button
						variant="ghost"
						size="icon"
						aria-label={m.common_undo()}
						title={m.common_undo()}
						aria-keyshortcuts={shortcuts.aria('undo-move')}
						disabled={!analyze.study.canUndo}
						onclick={() => void undo()}
					>
						<Undo2Icon class="rtl:-scale-x-100" />
					</Button>
					<Button
						variant="ghost"
						size="icon"
						aria-label={m.analysis_flip()}
						title={m.analysis_flip()}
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
			</div>
		</Card.Footer>
	</Card.Root>
{/snippet}

<!-- One menu for the button and for a right click on any move. -->
<DropdownMenu.Root bind:open={menuOpen}>
	{#if menu && analyze.moves.has(menu.id)}
		{@const move = analyze.moves.get(menu.id)!}
		{@const anchor = menu.anchor}
		<DropdownMenu.Content
			class="w-auto"
			align="end"
			customAnchor={anchor}
			onCloseAutoFocus={(event) => {
				event.preventDefault();
				// The comment's field has the focus already.
				if (analyze.commentOn === null) anchor.focus();
			}}
		>
			{#if move.id !== 0}
				<DropdownMenu.Label dir="auto">
					{m.analysis_move_actions({ move: numbered(analyze.moves, move) })}
				</DropdownMenu.Label>
				{#if isInSideLine(analyze.moves, move.id)}
					<DropdownMenu.Item onSelect={() => void change({ kind: 'promote', id: move.id })}>
						{m.analysis_promote()}
					</DropdownMenu.Item>
					<DropdownMenu.Item onSelect={() => void change({ kind: 'makeMainLine', id: move.id })}>
						{m.analysis_make_main_line()}
					</DropdownMenu.Item>
				{/if}
			{/if}
			<DropdownMenu.Item onSelect={() => (analyze.commentOn = move.id)}>
				{move.comment ? m.analysis_edit_comment() : m.analysis_add_comment()}
			</DropdownMenu.Item>
			{#if move.id !== 0}
				<DropdownMenu.Item
					variant="destructive"
					onSelect={() => void change({ kind: 'delete', id: move.id })}
				>
					{m.analysis_delete_from_here()}
				</DropdownMenu.Item>
			{/if}
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => void copyFen()}>{m.analysis_copy_fen()}</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => void copyPgn()}>{m.analysis_copy_pgn()}</DropdownMenu.Item>
			<DropdownMenu.Item disabled={analyze.isBlank} onSelect={() => void change({ kind: 'clear' })}>
				{m.analysis_new()}
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	{/if}
</DropdownMenu.Root>

{#if setup}
	<BoardScreen board={editorBoard} panel={editor} panelLabel={m.setup_title()} />
{:else}
	<BoardScreen {board} {bar} {panel} panelLabel={m.analysis_game()} />
{/if}
