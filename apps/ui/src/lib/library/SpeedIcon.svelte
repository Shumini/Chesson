<!--
	@component
	The kind of time control as a small picture: each has its own shape, and its colour only helps to spot it
	(FR-ACC-05). It has no name of its own, so write the kind beside it, at least for screen readers.
-->
<script lang="ts" module>
	import type { Component } from 'svelte';
	import type { LucideProps } from '@lucide/svelte';
	import HourglassIcon from '@lucide/svelte/icons/hourglass';
	import RocketIcon from '@lucide/svelte/icons/rocket';
	import SunIcon from '@lucide/svelte/icons/sun';
	import TimerIcon from '@lucide/svelte/icons/timer';
	import ZapIcon from '@lucide/svelte/icons/zap';
	import type { SpeedDto as Speed } from '#lib/bindings.ts';
	import { cn } from '#lib/utils.ts';

	const ICONS: Record<Speed, { Icon: Component<LucideProps>; class: string }> = {
		bullet: { Icon: RocketIcon, class: 'text-chart-5' },
		blitz: { Icon: ZapIcon, class: 'text-chart-3' },
		rapid: { Icon: TimerIcon, class: 'text-chart-2' },
		classical: { Icon: HourglassIcon, class: 'text-chart-1' },
		daily: { Icon: SunIcon, class: 'text-chart-4' }
	};
</script>

<script lang="ts">
	let { speed, class: className }: { speed: Speed; class?: string } = $props();

	const { Icon, class: colour } = $derived(ICONS[speed]);
</script>

<Icon class={cn('size-4 shrink-0', colour, className)} aria-hidden="true" />
