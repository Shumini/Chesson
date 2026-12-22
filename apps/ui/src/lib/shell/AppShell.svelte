<!--
	@component
	The frame of the app: the navigation and the screen beside or above it (FR-APP-01). The navigation is a bottom
	bar, a rail or a labelled sidebar, by the window rules in `navigation.ts`, and is the same on every screen, so it
	never jumps. The screen gets the rest of the window.
-->
<script lang="ts">
	import CalendarCheckIcon from '@lucide/svelte/icons/calendar-check';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import TargetIcon from '@lucide/svelte/icons/target';
	import type { Component, Snippet } from 'svelte';
	import { tv } from 'tailwind-variants';
	import { ariaShortcut } from '#lib/actions/keys.ts';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { destinationOf, destinations, navigationForm, type Destination } from './navigation.ts';

	interface Props {
		/** The path of the screen that is open. */
		path: string;
		/** The screen. */
		children: Snippet;
	}

	let { path, children }: Props = $props();

	const looks: Record<Destination['id'], { icon: Component<{ class?: string }>; colour: string }> = {
		today: { icon: CalendarCheckIcon, colour: 'text-tab-today' },
		review: { icon: ClipboardListIcon, colour: 'text-tab-review' },
		train: { icon: TargetIcon, colour: 'text-tab-train' },
		analyze: { icon: ChartLineIcon, colour: 'text-tab-analyze' },
		settings: { icon: SettingsIcon, colour: 'text-muted-foreground' }
	};

	const styles = tv({
		slots: {
			frame: 'flex size-full',
			nav: 'flex shrink-0 bg-sidebar',
			link: 'group flex items-center rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring',
			pill: 'grid place-items-center',
			icon: 'size-5'
		},
		variants: {
			form: {
				bar: {
					frame: 'flex-col-reverse',
					nav: 'min-h-nav w-full items-stretch justify-around border-t text-nav font-medium pointer-coarse:gap-2',
					link: 'flex-1 flex-col justify-center gap-1',
					pill: 'rounded-full'
				},
				rail: {
					nav: 'w-nav flex-col gap-2 overflow-y-auto text-nav font-medium',
					link: 'mx-1 flex-col justify-center gap-1',
					pill: 'rounded-full'
				},
				sidebar: {
					nav: 'w-sidebar flex-col gap-1 pointer-coarse:gap-2 overflow-y-auto p-3 text-sm font-medium',
					link: 'min-h-10 gap-3 px-3 pointer-coarse:min-h-12'
				}
			},
			current: {
				true: { link: 'font-semibold text-sidebar-foreground' },
				false: { link: 'text-muted-foreground hover:text-sidebar-foreground' }
			},
			last: { true: {}, false: {} }
		},
		compoundVariants: [
			{ form: ['bar', 'rail'], current: true, class: { pill: 'bg-card shadow-1' } },
			{ form: ['bar', 'rail'], current: false, class: { pill: 'group-hover:bg-sidebar-accent' } },
			{ form: 'sidebar', current: true, class: { link: 'bg-card shadow-1' } },
			{ form: 'sidebar', current: false, class: { link: 'hover:bg-sidebar-accent' } },
			{ form: ['rail', 'sidebar'], last: true, class: { link: 'mt-auto' } }
		]
	});

	let width = $state(0);
	let height = $state(0);
	// These elements have the widths that the tokens give, so that they follow the text size.
	let rem = $state(0);
	let sidebar = $state(0);
	let rail = $state(0);
	let panelMin = $state(0);
	let panelMax = $state(0);

	const chosen = $derived(
		remembered.panel === null ? null : Math.min(Math.max(remembered.panel, panelMin), panelMax)
	);
	const form = $derived(navigationForm(width, height, { rem, rail, sidebar, panelMin, chosen }));
	const current = $derived(destinationOf(path));
	const look = $derived(styles({ form }));
</script>

<div data-slot="app-shell" class={look.frame()} bind:clientWidth={width} bind:clientHeight={height}>
	<div class="invisible absolute w-4" bind:clientWidth={rem}></div>
	<div class="invisible absolute w-sidebar" bind:clientWidth={sidebar}></div>
	<div class="invisible absolute w-nav" bind:clientWidth={rail}></div>
	<div class="invisible absolute w-panel-min" bind:clientWidth={panelMin}></div>
	<div class="invisible absolute w-panel-max" bind:clientWidth={panelMax}></div>

	<nav aria-label="Main" data-form={form} class={look.nav()}>
		{#if form === 'sidebar'}
			<p class="px-3 py-2 text-base font-semibold">Chesson</p>
		{/if}
		{#each destinations as destination, i (destination.id)}
			{@const { icon: Icon, colour } = looks[destination.id]}
			{@const state = {
				form,
				current: destination === current,
				last: i === destinations.length - 1
			}}
			<a
				href={destination.href}
				class={look.link(state)}
				aria-current={destination === current ? 'page' : undefined}
				aria-keyshortcuts={ariaShortcut(destination.shortcut)}
			>
				<span class={look.pill(state)}><Icon class={look.icon({ class: colour })} /></span>
				{destination.label}
			</a>
		{/each}
	</nav>

	<div data-slot="app-shell-screen" class="min-h-0 min-w-0 flex-1">
		{@render children()}
	</div>
</div>

<style>
	/* The labels in the bar and the rail stop growing at 1.3 times the normal text size (NFR-A11Y-05), so what is
	   around them stops as well. Otherwise five items wouldn't fit across a phone. */
	nav[data-form='bar'],
	nav[data-form='rail'] {
		--step: min(var(--spacing-1), 5.2px);

		a {
			min-block-size: calc(12 * var(--step));
		}

		a > span {
			inline-size: calc(12 * var(--step));
			block-size: calc(7 * var(--step));
		}

		:global(svg) {
			inline-size: calc(5 * var(--step));
			block-size: calc(5 * var(--step));
		}
	}

	/* Edge to edge on phones: the backgrounds reach the screen's edges, the content stays inside the safe area. */
	nav[data-form='bar'] {
		padding-block-end: env(safe-area-inset-bottom);
	}

	nav[data-form='rail'] {
		box-sizing: content-box;
		padding-block: calc(var(--spacing-3) + env(safe-area-inset-top))
			calc(var(--spacing-3) + env(safe-area-inset-bottom));
		padding-inline-start: env(safe-area-inset-left);
	}

	[data-slot='app-shell-screen'] {
		padding-block-start: env(safe-area-inset-top);
		padding-inline-end: env(safe-area-inset-right);
	}

	nav:not([data-form='bar']) + [data-slot='app-shell-screen'] {
		padding-block-end: env(safe-area-inset-bottom);
	}

	/* In high contrast everything is on white or black, so lines take the place of the tints. */
	:global([data-contrast='more']) nav {
		&:not([data-form='bar']) {
			box-shadow: inset -1px 0 0 var(--sidebar-border);
		}

		&:not([data-form='sidebar']) a[aria-current] > span,
		&[data-form='sidebar'] a[aria-current]:not(:focus-visible) {
			box-shadow: inset 0 0 0 2px var(--sidebar-foreground);
		}
	}
</style>
