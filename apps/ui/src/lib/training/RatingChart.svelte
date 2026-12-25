<!--
	@component
	The puzzle rating after each attempt (FR-TAC-02). The pointer, or the arrow keys with the focus on the chart, reads
	off the rating and the day.
-->
<script lang="ts">
	import { formatDay } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { scaleOf } from './scale.ts';
	import type { Progress } from './training.svelte.ts';

	interface Props {
		/** Two or more. */
		ratings: Progress['ratings'];
	}

	let { ratings }: Props = $props();

	const last = $derived(ratings.length - 1);
	const scale = $derived(scaleOf(ratings.map(({ rating }) => rating)));
	/** In percent of the plot. */
	const x = (i: number) => (100 * i) / last;
	const y = (rating: number) => (100 * (scale.high - rating)) / (scale.high - scale.low);
	const line = $derived(
		ratings.map(({ rating }, i) => `${i === 0 ? 'M' : 'L'}${x(i)} ${y(rating)}`).join('')
	);

	let plot = $state<HTMLElement>();
	/** The attempt that is read off. The last one until the player chooses another. */
	let chosen = $state<number | null>(null);
	const at = $derived(Math.min(chosen ?? last, last));
	const textAt = (i: number) =>
		m.training_chart_at({ rating: ratings[i]!.rating, date: formatDay(ratings[i]!.at) });

	function onPointerMove(event: PointerEvent) {
		const { left, width } = plot!.getBoundingClientRect();
		const i = Math.round(((event.clientX - left) / width) * last);
		chosen = Math.min(Math.max(i, 0), last);
	}

	function onKeydown(event: KeyboardEvent) {
		const to = {
			ArrowLeft: at - 1,
			ArrowDown: at - 1,
			ArrowRight: at + 1,
			ArrowUp: at + 1,
			PageDown: at - 10,
			PageUp: at + 10,
			Home: 0,
			End: last
		}[event.key];
		if (to === undefined) return;
		event.preventDefault();
		chosen = Math.min(Math.max(to, 0), last);
	}
</script>

<!-- Time goes from left to right in every language, as in the graph of a game. -->
<div data-slot="rating-chart" dir="ltr" class="grid gap-1 text-xs text-muted-foreground tabular-nums">
	<div class="grid grid-cols-content-action gap-2">
		<div
			bind:this={plot}
			role="slider"
			tabindex="0"
			aria-label={m.training_chart()}
			aria-valuemin={0}
			aria-valuemax={last}
			aria-valuenow={at}
			aria-valuetext={textAt(at)}
			class="relative h-chart touch-pan-y rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring"
			onpointermove={onPointerMove}
			onpointerdown={onPointerMove}
			onpointerleave={() => (chosen = null)}
			onkeydown={onKeydown}
			onblur={() => (chosen = null)}
		>
			<svg
				viewBox="0 0 100 100"
				preserveAspectRatio="none"
				aria-hidden="true"
				class="absolute inset-0 size-full overflow-visible"
			>
				{#each scale.lines as rating (rating)}
					<path data-slot="level" d="M0 {y(rating)}H100" />
				{/each}
				<path data-slot="line" d={line} />
			</svg>
			{#if chosen !== null}
				<div data-slot="chosen" class="absolute inset-y-0 bg-muted-foreground" style:left="{x(at)}%"></div>
				<div
					data-slot="readout"
					aria-hidden="true"
					class="pointer-events-none absolute z-10 rounded-sm bg-popover px-2 py-1 whitespace-nowrap text-popover-foreground shadow-3 ring-1 ring-foreground/10"
					style:left="{x(at)}%"
					style:--back="{x(at)}%"
				>
					{textAt(at)}
				</div>
			{/if}
			<div
				data-slot="dot"
				class="absolute rounded-full"
				style:left="{x(at)}%"
				style:top="{y(ratings[at]!.rating)}%"
			></div>
		</div>
		<div class="grid" aria-hidden="true">
			<!-- The widest of them makes the room. -->
			{#each scale.lines as rating (rating)}
				<span data-slot="label" class="relative col-start-1 row-start-1 text-end" style:top="{y(rating)}%">
					{rating}
				</span>
			{/each}
		</div>
	</div>
	<div class="grid grid-cols-content-action gap-2" aria-hidden="true">
		<div class="flex justify-between gap-2">
			<span>{formatDay(ratings[0]!.at)}</span>
			{#if formatDay(ratings[last]!.at) !== formatDay(ratings[0]!.at)}
				<span>{formatDay(ratings[last]!.at)}</span>
			{/if}
		</div>
		<span class="invisible">{scale.high}</span>
	</div>
</div>

<style>
	path {
		fill: none;
		vector-effect: non-scaling-stroke;
	}

	[data-slot='level'] {
		stroke: var(--border);
		stroke-width: 1px;
	}

	[data-slot='line'] {
		stroke: var(--chart-1);
		stroke-width: 2px;
		stroke-linejoin: round;
		stroke-linecap: round;
	}

	[data-slot='label'] {
		block-size: 0;
		line-height: 0;
	}

	[data-slot='chosen'] {
		inline-size: 1px;
		translate: -50% 0;
	}

	[data-slot='dot'] {
		inline-size: var(--spacing-2);
		block-size: var(--spacing-2);
		translate: -50% -50%;
		background: var(--chart-1);
		box-shadow: 0 0 0 2px var(--card);
	}

	/* Above the chart, and never past its ends. */
	[data-slot='readout'] {
		inset-block-end: calc(100% + var(--spacing-1));
		translate: calc(-1 * var(--back)) 0;
	}
</style>
