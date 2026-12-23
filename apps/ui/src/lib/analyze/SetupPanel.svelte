<!--
	@component
	The panel beside the position editor (FR-ANA-02): the pieces, whose turn it is, who may still castle, en passant and
	the FEN. It names the rules that the position breaks, and lets only a legal one be analysed (UF-10).
-->
<script lang="ts">
	import EraserIcon from '@lucide/svelte/icons/eraser';
	import HandIcon from '@lucide/svelte/icons/hand';
	import { boardLook } from '#lib/board/look.svelte.ts';
	import { pieceImage, type PieceRole } from '#lib/board/theme.ts';
	import { pieceName, type Color, type Piece, type Role } from '#lib/chess/fen.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { CASTLING, problemText, START, type Setup, type Tool } from './setup.svelte.ts';

	interface Props {
		setup: Setup;
		/** Analyses the position. */
		ondone: (fen: string) => void;
		oncancel: () => void;
	}

	let { setup, ondone, oncancel }: Props = $props();

	const uid = $props.id();
	const ROLES: Role[] = ['K', 'Q', 'R', 'B', 'N', 'P'];
	const COLORS: Color[] = ['w', 'b'];

	// The text in the field: the board's position, until the player types another one.
	let fen = $derived(setup.fen);

	const isTool = (tool: Tool) =>
		typeof tool === 'object' && typeof setup.tool === 'object'
			? tool.color === setup.tool.color && tool.role === setup.tool.role
			: tool === setup.tool;

	const imageOf = ({ color, role }: Piece) =>
		pieceImage(boardLook.current.pieceSet, boardLook.current.palette, color, role.toLowerCase() as PieceRole);
</script>

{#snippet tool(value: Tool, name: string)}
	<label
		class="grid size-10 cursor-pointer place-items-center rounded-md border border-transparent hover:bg-muted has-checked:border-primary has-checked:bg-muted has-focus-visible:ring-3 has-focus-visible:ring-ring pointer-coarse:size-12"
		title={name}
	>
		<input
			type="radio"
			name="{uid}-tool"
			class="sr-only"
			aria-label={name}
			checked={isTool(value)}
			onchange={() => (setup.tool = value)}
		/>
		{#if value === 'move'}
			<HandIcon class="size-5" />
		{:else if value === 'remove'}
			<EraserIcon class="size-5" />
		{:else}
			<img src={imageOf(value)} alt="" class="size-8" />
		{/if}
	</label>
{/snippet}

<Card.Root size="sm" class="min-h-min flex-1">
	<Card.Header>
		<h1 class="text-xl font-semibold">{m.setup_title()}</h1>
		<Card.Description>{m.setup_help()}</Card.Description>
	</Card.Header>

	<Card.Content class="grid flex-1 grid-cols-1 content-start gap-4">
		<!-- White above black, as on the squares of a board: the same order in every language. -->
		<fieldset dir="ltr">
			<legend class="sr-only">{m.setup_pieces()}</legend>
			<div class="flex flex-wrap gap-1">
				{#each COLORS as color (color)}
					<div class="flex flex-wrap gap-1">
						{#each ROLES as role (role)}
							{@render tool({ color, role }, pieceName({ color, role }))}
						{/each}
					</div>
				{/each}
				<div class="flex gap-1">
					{@render tool('move', m.setup_move())}
					{@render tool('remove', m.setup_remove())}
				</div>
			</div>
		</fieldset>

		<div class="flex flex-wrap gap-2">
			<Button variant="outline" onclick={() => void setup.read(START)}>{m.setup_start()}</Button>
			<Button variant="outline" onclick={setup.clear}>{m.setup_clear()}</Button>
		</div>

		<div class="grid gap-2">
			<p id="{uid}-side" class="font-medium">{m.setup_side()}</p>
			<RadioGroup.Root
				aria-labelledby="{uid}-side"
				bind:value={
					() => (setup.draft.isWhiteToMove ? 'w' : 'b'),
					(side) => void setup.change({ isWhiteToMove: side === 'w' })
				}
			>
				{#each COLORS as color (color)}
					<div class="flex items-center gap-2">
						<RadioGroup.Item id="{uid}-side-{color}" value={color} />
						<label for="{uid}-side-{color}">{color === 'w' ? m.setup_white() : m.setup_black()}</label>
					</div>
				{/each}
			</RadioGroup.Root>
		</div>

		<fieldset>
			<legend class="mb-2 font-medium">{m.setup_castling()}</legend>
			<div class="grid grid-cols-pair gap-x-4 gap-y-2">
				{#each CASTLING as [right, , name] (right)}
					<div class="flex items-center gap-2">
						<Checkbox
							id="{uid}-{right}"
							disabled={!setup.castling[right]}
							bind:checked={
								() => setup.draft.castling[right] && setup.castling[right],
								(may) => void setup.change({ castling: { ...setup.draft.castling, [right]: may } })
							}
						/>
						<label for="{uid}-{right}" class={setup.castling[right] ? '' : 'text-muted-foreground'}>
							{name}
						</label>
					</div>
				{/each}
			</div>
		</fieldset>

		{#if setup.enPassant.length > 0}
			<div class="grid gap-2">
				<p id="{uid}-passant" class="font-medium">{m.setup_en_passant()}</p>
				<p id="{uid}-passant-help" class="text-muted-foreground">{m.setup_en_passant_help()}</p>
				<RadioGroup.Root
					aria-labelledby="{uid}-passant"
					aria-describedby="{uid}-passant-help"
					bind:value={
						() => setup.enPassant.find((square) => square === setup.draft.enPassant) ?? '',
						(square) => void setup.change({ enPassant: square || null })
					}
				>
					{#each ['', ...setup.enPassant] as square (square)}
						<div class="flex items-center gap-2">
							<RadioGroup.Item id="{uid}-passant-{square}" value={square} />
							<label for="{uid}-passant-{square}">{square || m.setup_none()}</label>
						</div>
					{/each}
				</RadioGroup.Root>
			</div>
		{/if}

		<form
			class="grid gap-2"
			onsubmit={(event) => {
				event.preventDefault();
				void setup.read(fen);
			}}
		>
			<label for="{uid}-fen" class="font-medium">{m.setup_fen()}</label>
			<Input
				id="{uid}-fen"
				bind:value={fen}
				dir="ltr"
				autocomplete="off"
				autocapitalize="off"
				spellcheck={false}
				aria-invalid={setup.error ? true : undefined}
				aria-describedby={setup.error ? `${uid}-error` : undefined}
				class="h-10 font-mono"
				onchange={() => void setup.read(fen)}
			/>
			{#if setup.error}
				<p id="{uid}-error" role="alert" class="text-destructive">{setup.error}</p>
			{/if}
		</form>

		<div role="status">
			{#if setup.problems.length > 0}
				<ul class="grid gap-1 text-destructive">
					{#each setup.problems as problem (problem)}
						<li>{problemText(problem)}</li>
					{/each}
				</ul>
			{/if}
		</div>
	</Card.Content>

	<Card.Footer class="flex-wrap gap-2">
		<Button disabled={!setup.legal} onclick={() => ondone(setup.legal!)}>{m.setup_analyse()}</Button>
		<Button variant="outline" onclick={oncancel}>{m.common_cancel()}</Button>
	</Card.Footer>
</Card.Root>
