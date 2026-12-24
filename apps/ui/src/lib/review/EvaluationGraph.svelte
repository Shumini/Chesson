<!--
	@component
	Who was better after each move of the game, by White's chance to win (FR-REV-05). White's share is as light as in the
	evaluation bar. Dots mark the Inaccuracies, Mistakes, Misses and Blunders, a worse move has a bigger one, and lines
	show where the middlegame and the endgame begin. A press goes to that move. With the focus on it, the keys that go
	through the game do the same.
-->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { formatPosition } from '#lib/analyze/score.ts';
	import San from '#lib/chess/San.svelte';
	import { isLapse, LABELS, LAPSE_FILLS, LAPSES } from './labels.ts';
	import type { Report } from './review.svelte.ts';
	import Seal from './Seal.svelte';

	interface Props {
		report: Pick<Report, 'positions' | 'of' | 'middlegame' | 'endgame'>;
		/** The half-move on the board. */
		ply: number;
		/** The moves by their half-move, as in `12... a5`. */
		nameOf: (ply: number) => string;
		onselect: (ply: number) => void;
	}

	let { report, ply, nameOf, onselect }: Props = $props();

	const last = $derived(Math.max(report.of - 1, 1));
	const positions = $derived(report.positions);
	/** Across, in percent. */
	const x = (ply: number) => (100 * ply) / last;

	/** White's part, from the bottom up to the line. */
	const area = $derived.by(() => {
		if (positions.length < 2) return '';
		const points = positions.map(({ whitePercent }, i) => `L${x(i)} ${100 - whitePercent}`);
		return `M0 100${points.join('')}L${x(positions.length - 1)} 100Z`;
	});

	/** The worst last, so that it is drawn over the others. */
	const dots = $derived(
		positions
			.flatMap(({ played, whitePercent }, ply) => {
				const label = played?.label;
				if (!label || !isLapse(label)) return [];
				return [{ ply, top: 100 - whitePercent, label }];
			})
			.toSorted((a, b) => LAPSES.indexOf(a.label) - LAPSES.indexOf(b.label))
	);

	const phases = $derived.by(() => {
		const { middlegame, endgame } = report;
		const starts = [
			{ name: m.review_phase_opening(), from: 0 },
			...(middlegame === null ? [] : [{ name: m.review_phase_middlegame(), from: middlegame }]),
			...(endgame === null ? [] : [{ name: m.review_phase_endgame(), from: endgame }])
		];
		return starts
			.map((phase, i) => ({ ...phase, to: starts[i + 1]?.from ?? last }))
			.filter(({ from, to }) => to > from);
	});

	let plot = $state<HTMLElement>();
	/** The half-move under the pointer. */
	let hovered = $state<number | null>(null);

	function plyAt(event: PointerEvent | MouseEvent): number {
		const { left, width } = plot!.getBoundingClientRect();
		const ply = Math.round(((event.clientX - left) / width) * last);
		return Math.min(Math.max(ply, 0), positions.length - 1);
	}

	const scoreAt = (ply: number) => formatPosition(positions[ply]!);

	const text = $derived.by(() => {
		const at = positions[ply];
		if (!at) return m.review_graph_unknown({ move: nameOf(ply) });
		const words = { move: nameOf(ply), score: scoreAt(ply) };
		return at.played
			? m.review_graph_at_marked({ ...words, label: LABELS[at.played.label] })
			: m.review_graph_at(words);
	});
</script>

<!-- Time goes from left to right in every language, as in the move list. -->
<div data-slot="evaluation-graph" dir="ltr" class="grid grid-cols-1 gap-1">
	<div
		bind:this={plot}
		role="slider"
		tabindex="0"
		aria-label={m.review_graph()}
		aria-valuemin={0}
		aria-valuemax={last}
		aria-valuenow={ply}
		aria-valuetext={text}
		class="relative h-16 cursor-pointer rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring"
		onpointermove={(event) => (hovered = event.pointerType === 'touch' ? null : plyAt(event))}
		onpointerleave={() => (hovered = null)}
		onclick={(event) => onselect(plyAt(event))}
		onkeydown={(event) => {
			// The keys that go through the game are the same everywhere on the screen. A slider has these two as well.
			const step = { PageUp: 10, PageDown: -10 }[event.key];
			if (step === undefined) return;
			event.preventDefault();
			onselect(Math.min(Math.max(ply + step, 0), positions.length - 1));
		}}
	>
		<svg
			viewBox="0 0 100 100"
			preserveAspectRatio="none"
			aria-hidden="true"
			class="absolute inset-0 size-full rounded-sm"
		>
			<path data-slot="known" d="M0 0H{x(Math.max(positions.length - 1, 0))}V100H0Z" />
			<path data-slot="white" d={area} />
			<path data-slot="middle" d="M0 50H100" />
			{#each phases.slice(1) as { from } (from)}
				<path data-slot="phase" d="M{x(from)} 0V100" />
			{/each}
		</svg>
		<div data-slot="now" class="absolute inset-y-0 bg-primary" style:left="{x(ply)}%"></div>
		{#each dots as { ply, top, label } (ply)}
			<div
				data-slot="lapse"
				data-ply={ply}
				data-label={label}
				class={LAPSE_FILLS[label]}
				style:left="{x(ply)}%"
				style:top="{top}%"
			></div>
		{/each}
		{#if hovered !== null && positions[hovered]}
			{@const { played } = positions[hovered]!}
			<div
				data-slot="hovered"
				class="absolute inset-y-0 bg-muted-foreground"
				style:left="{x(hovered)}%"
			></div>
			<div
				data-slot="readout"
				aria-hidden="true"
				class="pointer-events-none absolute z-10 rounded-sm bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-3"
				style:left="{x(hovered)}%"
				style:--back="{x(hovered)}%"
			>
				<strong class="font-semibold tabular-nums">
					{scoreAt(hovered)}
				</strong>
				<span class="text-muted-foreground"><San text={nameOf(hovered)} /></span>
				{#if played}<Seal kind={played.label} class="size-seal align-text-bottom" />{/if}
			</div>
		{/if}
	</div>
	<div data-slot="phases" class="flex text-xs text-muted-foreground">
		{#each phases as { name, from, to } (from)}
			<span class="truncate not-first:ps-1" style:width="{x(to) - x(from)}%">{name}</span>
		{/each}
	</div>
</div>

<style>
	/* In a low window the moves need the room. The lines still show where the phases begin. */
	@media (height < 700px) {
		[role='slider'] {
			block-size: var(--spacing-8);
		}

		[data-slot='phases'] {
			display: none;
		}
	}

	@media (height < 700px) and (pointer: coarse) {
		[role='slider'] {
			block-size: var(--spacing-12);
		}
	}

	[data-slot='known'] {
		fill: var(--eval-black);
	}

	[data-slot='white'] {
		fill: var(--eval-white);
	}

	path {
		vector-effect: non-scaling-stroke;
	}

	/* On both White's part and Black's, a half-tone is seen. */
	[data-slot='middle'],
	[data-slot='phase'] {
		fill: none;
		stroke: var(--muted-foreground);
		stroke-width: 1px;
	}

	[data-slot='phase'] {
		stroke-dasharray: 3 3;
	}

	/* White's part would melt into a light page, and Black's into a dark one. What isn't known yet is empty. */
	[role='slider']::after {
		position: absolute;
		inset: 0;
		border: 1px solid var(--input);
		border-radius: inherit;
		content: '';
		pointer-events: none;
	}

	[data-slot='now'],
	[data-slot='hovered'] {
		inline-size: 1px;
		translate: -50% 0;
	}

	/* The edge keeps it visible on both White's part and Black's. */
	[data-slot='now'] {
		inline-size: 2px;
		box-shadow: 0 0 0 1px var(--background);
	}

	/* Small, because a long game has many. The worst ones lie on top. */
	[data-slot='lapse'] {
		position: absolute;
		inline-size: 8px;
		block-size: 8px;
		translate: -50% -50%;
		border-radius: 50%;
		box-shadow: 0 0 0 1px var(--background);
	}

	[data-label='inaccuracy'] {
		inline-size: 6px;
		block-size: 6px;
	}

	[data-label='blunder'] {
		inline-size: 11px;
		block-size: 11px;
	}

	/* Above the graph, and never past its ends. */
	[data-slot='readout'] {
		inset-block-end: calc(100% + var(--spacing-1));
		translate: calc(-1 * var(--back)) 0;
	}
</style>
