<!--
	@component
	Text entry for moves, for players who prefer typing to the board (FR-ANA-09). While they type, Rust lists the moves
	that the text can mean, in SAN ("Nf3") or UCI ("g1f3"). Enter plays the only one, or asks to choose.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { MoveDto_Serialize as Move } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** The position on the board. */
		fen: string;
		/** The moves that a text can mean, the likeliest first. */
		suggest: (fen: string, text: string) => Promise<Move[]>;
		/** Plays a move, in UCI. */
		onplay: (uci: string) => Promise<void>;
		disabled?: boolean;
		/** Something else on the screen is the main thing to do now. */
		isSecondary?: boolean;
	}

	let { fen, suggest, onplay, disabled = false, isSecondary = false }: Props = $props();

	/** The rest is found by typing on. */
	const MOST = 8;

	const uid = $props.id();
	let value = $state('');
	let moves = $state.raw<Move[]>([]);
	/** The move that the arrow keys chose. */
	let active = $state(-1);
	let open = $state(false);
	/** Why the last text was not played. */
	let error = $state<string | null>(null);
	let busy = $state(false);
	let asked = 0;

	const shown = $derived(moves.slice(0, MOST));

	/** The moves for the text as it is now, or `null` if it has changed meanwhile. */
	async function look(): Promise<Move[] | null> {
		const question = (asked += 1);
		const found = value.trim() === '' ? [] : await suggest(fen, value);
		if (question !== asked) return null;
		moves = found;
		active = -1;
		return found;
	}

	/** Looks the moves up while the player types. */
	async function refresh() {
		try {
			await look();
		} catch {
			// Playing it will tell.
			moves = [];
		}
	}

	// On another position the same text means other moves.
	$effect(() => {
		void fen;
		untrack(() => {
			moves = [];
			active = -1;
			void refresh();
		});
	});

	function onInput() {
		error = null;
		open = true;
		void refresh();
	}

	async function play(move: Move) {
		await onplay(move.uci);
		value = '';
		moves = [];
		// The position has changed, which asked about the text once more.
		asked += 1;
		open = false;
		error = null;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy || value.trim() === '') return;
		busy = true;
		error = null;
		try {
			const chosen = open ? shown[active] : undefined;
			const found = chosen ? [chosen] : await look();
			if (!found) return;
			if (found.length === 1) await play(found[0]!);
			else if (found.length === 0) error = m.analysis_not_a_move({ text: value.trim() });
			else {
				open = true;
				error = m.analysis_several_moves({ count: found.length });
			}
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && open && shown.length > 0) open = false;
		else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && shown.length > 0) {
			const step = event.key === 'ArrowDown' ? 1 : -1;
			active = open ? (active + step + shown.length) % shown.length : step === 1 ? 0 : shown.length - 1;
			open = true;
		} else return;
		event.preventDefault();
	}
</script>

<form data-slot="move-input" class="grid gap-2" onsubmit={submit}>
	<div class="flex flex-wrap justify-between gap-x-2 text-sm">
		<label for="{uid}-move" class="font-medium">{m.board_type_move()}</label>
		<p id="{uid}-hint" data-slot="move-input-hint" class="text-muted-foreground">
			{m.board_type_move_help()}
		</p>
	</div>
	<div class="relative flex flex-1 gap-2">
		<Input
			id="{uid}-move"
			bind:value
			{disabled}
			type="text"
			role="combobox"
			aria-autocomplete="list"
			aria-expanded={open && shown.length > 0}
			aria-controls="{uid}-moves"
			aria-activedescendant={open && active >= 0 ? `${uid}-move-${active}` : undefined}
			maxlength={16}
			autocomplete="off"
			autocapitalize="off"
			spellcheck={false}
			dir="ltr"
			aria-invalid={error ? true : undefined}
			aria-describedby={error ? `${uid}-hint ${uid}-error` : `${uid}-hint`}
			class="h-10 font-mono"
			oninput={onInput}
			onkeydown={onKeydown}
			onblur={() => (open = false)}
		/>
		<!-- The field keeps the focus, and with it the move that was chosen in the list. -->
		<Button
			variant={isSecondary ? 'outline' : 'default'}
			type="submit"
			size="lg"
			{disabled}
			loading={busy}
			onmousedown={(event) => event.preventDefault()}
		>
			{m.board_play()}
		</Button>
		<!-- Above the field, over the list of moves, so that it never covers the board. -->
		<ul
			id="{uid}-moves"
			role="listbox"
			dir="ltr"
			aria-label={m.analysis_suggestions()}
			hidden={!open || shown.length === 0}
			class="absolute inset-x-0 bottom-full z-10 mb-1 flex flex-wrap gap-1 rounded-md bg-popover p-1 text-popover-foreground shadow-3 ring-1 ring-foreground/10 [[hidden]]:hidden"
		>
			{#each shown as move, i (move.uci)}
				<!-- The field keeps the focus and has the keys. -->
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<li
					id="{uid}-move-{i}"
					role="option"
					aria-selected={i === active}
					class="grid min-h-7 min-w-12 cursor-default place-items-center rounded-sm px-2 font-mono text-sm hover:bg-muted pointer-coarse:min-h-12 aria-selected:bg-accent aria-selected:text-accent-foreground"
					onmousedown={(event) => event.preventDefault()}
					onclick={() => void play(move).catch((e: unknown) => (error = messageOf(e)))}
				>
					{move.san}
				</li>
			{/each}
		</ul>
	</div>
	{#if error}
		<p id="{uid}-error" class="text-sm text-destructive" role="alert">{error}</p>
	{/if}
</form>

<style>
	/* On a low screen the name stands beside the field, which leaves the list of moves one more row. The hint is still
	   read out. */
	@container (height < 700px) {
		[data-slot='move-input'] {
			display: flex;
			flex-wrap: wrap;
			align-items: center;
		}

		[data-slot='move-input-hint'] {
			position: absolute;
			clip-path: inset(50%);
		}
	}
</style>
