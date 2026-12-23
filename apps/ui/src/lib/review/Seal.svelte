<!--
	@component
	The kind of a move as a seal of wax (FR-UI-03): every kind has a colour, a sign and an edge of its own. Brilliant
	and Great have a white ring, and Brilliant glows in the light blue of the sky. It is a picture only: write the name of
	the kind beside it, or for screen readers.
-->
<script lang="ts">
	import type { ClassValue } from 'svelte/elements';
	import type { Label } from './labels.ts';
	import { STAMPS, WAX } from './seals.ts';

	interface Props {
		kind: Label;
		/** Its size, and where it stands. */
		class?: ClassValue;
		/** It is pressed onto the page as it appears, and then Brilliant begins to glow. */
		isStamped?: boolean;
	}

	let { kind, class: className = 'size-5', isStamped = false }: Props = $props();

	const stamp = $derived(STAMPS[kind]);
	const isShining = $derived(kind === 'brilliant' || kind === 'great');
</script>

{#snippet sign()}
	{#if stamp.lines}<path data-part="lines" d={stamp.lines} stroke-width={stamp.width ?? 9} />{/if}
	{#if stamp.shape}<path data-part="shape" d={stamp.shape} />{/if}
{/snippet}

<svg
	data-slot="seal"
	data-kind={kind}
	viewBox="0 0 100 100"
	aria-hidden="true"
	data-stamped={isStamped || undefined}
	class={['inline-block shrink-0', className]}
	style:--wax="var(--seal-{kind})"
	style:--face="var(--seal-{kind}-face)"
	style:--sign={isShining ? 'var(--seal-white)' : 'var(--seal-ivory)'}
>
	{#if kind === 'brilliant'}
		<path data-part="glow" d={WAX[kind]} stroke-width="26" />
		<path data-part="glow" d={WAX[kind]} stroke-width="13" />
	{/if}
	<path data-part="below" d={WAX[kind]} />
	<!-- The light comes from the left, as on the pieces. Inside the edge, so that the darker side stays in view. -->
	<path data-part="wax" d={WAX[kind]} transform="translate(2.4 1.2) scale(0.93)" />
	<path data-part="light" d="M13 47A38 38 0 0 1 45 12" />
	<circle data-part="edge" cx="50" cy="50" r="34" />
	<circle data-part="rim" cx="51" cy="51.5" r="32.5" />
	<circle data-part="face" cx="50" cy="50" r="32" />
	{#if isShining}
		<circle data-part="ring-below" cx="50.5" cy="50.7" r="33" />
		<circle data-part="ring" cx="49.7" cy="49.5" r="33" />
	{/if}
	<g data-part="pressed" transform="translate(1.6 2.4)">{@render sign()}</g>
	<g data-part="sign">{@render sign()}</g>
	<path data-part="shine" d="M21 25q4-6 10-9M37 13.2h.01" />
</svg>

<style>
	svg {
		--deep: color-mix(in oklab, var(--face), black 32%);
		overflow: visible;
	}

	[data-part='glow'] {
		fill: none;
		stroke: var(--wax);
		stroke-linejoin: round;
		opacity: 0.35;
	}

	[data-part='below'] {
		fill: var(--face);
	}

	[data-part='wax'] {
		fill: var(--wax);
	}

	[data-part='light'],
	[data-part='shine'] {
		fill: none;
		stroke: color-mix(in oklab, var(--wax), white 30%);
		stroke-width: 5;
		stroke-linecap: round;
	}

	[data-part='shine'] {
		stroke: color-mix(in oklab, var(--wax), white 90%);
		stroke-width: 4;
	}

	[data-part='edge'] {
		fill: var(--deep);
	}

	[data-part='rim'] {
		fill: color-mix(in oklab, var(--wax), white 30%);
	}

	[data-part='face'] {
		fill: var(--face);
	}

	[data-part='ring'],
	[data-part='ring-below'] {
		fill: none;
		stroke: var(--seal-white);
		stroke-width: 3;
	}

	[data-part='ring-below'] {
		stroke: var(--deep);
		stroke-width: 4.5;
	}

	g {
		--ink: var(--sign);
	}

	[data-part='pressed'] {
		--ink: var(--deep);
	}

	[data-part='lines'],
	[data-part='shape'] {
		fill: none;
		stroke: var(--ink);
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	[data-part='shape'] {
		fill: var(--ink);
		stroke-width: 5;
	}

	/* Once, and nothing flashes (NFR-SAFE-04). */
	@media (prefers-reduced-motion: no-preference) {
		[data-stamped] {
			animation: press var(--duration-slow) var(--ease-out) backwards;
		}

		[data-stamped] [data-part='glow'] {
			animation: glow var(--duration-slow) var(--ease-out) var(--duration-slow) backwards;
		}
	}

	@keyframes glow {
		from {
			opacity: 0;
			stroke-width: 0;
		}
	}

	@keyframes press {
		from {
			opacity: 0;
			scale: 1.8;
		}
	}
</style>
