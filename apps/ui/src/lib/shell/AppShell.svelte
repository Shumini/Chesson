<!--
	@component
	The frame of the app: the navigation and the screen beside or above it (FR-APP-01). The navigation is a bottom
	bar, a rail or a labelled sidebar, by the window rules in `navigation.ts`, and is the same on every screen, so it
	never jumps. While the player is at a task of the day, a strip above the screen stands in its place (UF-04). The
	screen gets the rest of the window. The labels of the bar and the rail stop growing at 1.3 times the normal text
	size, and show large while they are held down (NFR-A11Y-05).
-->
<script lang="ts">
	import CalendarCheckIcon from '@lucide/svelte/icons/calendar-check';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import CircleQuestionMarkIcon from '@lucide/svelte/icons/circle-question-mark';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import CirclePauseIcon from '@lucide/svelte/icons/circle-pause';
	import CloudOffIcon from '@lucide/svelte/icons/cloud-off';
	import HistoryIcon from '@lucide/svelte/icons/history';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import TargetIcon from '@lucide/svelte/icons/target';
	import type { Component, Snippet } from 'svelte';
	import { tv } from 'tailwind-variants';
	import { APP_NAME } from '#lib/app-name.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import type { Activity } from '#lib/jobs/format.ts';
	import JobsRing from '#lib/jobs/JobsRing.svelte';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { sectionOf } from '#lib/settings/sections.ts';
	import { destinationOf, destinations, navigationForm, type Destination } from './navigation.ts';

	interface Props {
		/** The path of the screen that is open. */
		path: string;
		/** What the jobs in the background do. While there is something to tell, a button opens their panel. */
		activity?: Activity | null;
		/** How much of what runs is done, in percent. `null` while that can't be told. */
		percentDone?: number | null;
		/** The app is kept off the network. */
		offline?: boolean;
		/** Opens the jobs panel. */
		onjobs?: () => void;
		/** Opens the help for the screen that is open. */
		onhelp?: () => void;
		/** Stands above the screen, in the place of the navigation. */
		strip?: Snippet | undefined;
		/** The screen. */
		children: Snippet;
	}

	let {
		path,
		activity = null,
		percentDone = null,
		offline = false,
		onjobs,
		onhelp,
		strip,
		children
	}: Props = $props();

	type Symbol = Component<{ class?: string; percent?: number | null }>;

	/** `edge` is the colour of the edge under the item of the current screen. */
	const looks: Record<
		Destination['id'],
		{ icon: Component<{ class?: string }>; colour: string; edge: string }
	> = {
		today: { icon: CalendarCheckIcon, colour: 'text-tab-today', edge: 'var(--color-tab-today)' },
		history: { icon: HistoryIcon, colour: 'text-tab-history', edge: 'var(--color-tab-history)' },
		review: { icon: ClipboardListIcon, colour: 'text-tab-review', edge: 'var(--color-tab-review)' },
		train: { icon: TargetIcon, colour: 'text-tab-train', edge: 'var(--color-tab-train)' },
		analyze: { icon: ChartLineIcon, colour: 'text-tab-analyze', edge: 'var(--color-tab-analyze)' },
		settings: { icon: SettingsIcon, colour: 'text-muted-foreground', edge: 'var(--muted-foreground)' }
	};

	const activities: Record<Activity, { icon: Symbol; look: string; words: string }> = {
		failed: { icon: CircleAlertIcon, look: 'text-destructive', words: m.shell_job_failed() },
		running: { icon: JobsRing, look: '', words: m.shell_jobs_running() },
		paused: { icon: CirclePauseIcon, look: '', words: m.shell_jobs_paused() }
	};

	const styles = tv({
		slots: {
			frame: 'flex size-full',
			nav: 'flex shrink-0 bg-sidebar',
			link: 'group flex items-center rounded-md outline-none select-none focus-visible:ring-3 focus-visible:ring-ring',
			pill: 'relative grid place-items-center',
			icon: 'size-5'
		},
		variants: {
			form: {
				bar: {
					frame: 'flex-col-reverse',
					nav: 'min-h-nav w-full items-stretch justify-around border-t text-nav font-medium',
					link: 'flex-auto flex-col justify-center gap-1',
					pill: 'rounded-md'
				},
				rail: {
					nav: 'min-w-nav flex-col gap-2 overflow-y-auto text-nav font-medium',
					link: 'mx-1 flex-col justify-center gap-1',
					pill: 'rounded-md'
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
			/** The first of those at the end. */
			last: { true: {}, false: {} }
		},
		compoundVariants: [
			{ form: ['bar', 'rail'], current: true, class: { pill: 'bg-tile pb-1' } },
			{ form: ['bar', 'rail'], current: false, class: { pill: 'group-hover:bg-sidebar-accent' } },
			{ form: 'sidebar', current: true, class: { link: 'bg-tile pb-1' } },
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

	/** How long a press lasts before the label shows large, in ms. */
	const HOLD = 500;
	interface Item {
		icon: Symbol;
		colour: string;
		label: string;
		/** For the ring of the jobs. */
		percent?: number | null;
	}
	/** The item whose label shows large. */
	let held = $state.raw<Item | null>(null);
	let timer: ReturnType<typeof setTimeout> | undefined;

	function hold(event: PointerEvent, item: Item) {
		release();
		if (event.button !== 0) return;
		// Up to 1.3 times the normal size the label itself is as large as the other text.
		if (form !== 'sidebar' && rem > 16 * 1.3) timer = setTimeout(() => (held = item), HOLD);
	}

	function release() {
		clearTimeout(timer);
		timer = undefined;
		held = null;
	}

	function onContextMenu(event: MouseEvent) {
		// A finger that holds the label opens the menu as well, on Android before the label shows. The right mouse button
		// doesn't come here with a hold.
		if (timer !== undefined) event.preventDefault();
	}

	/** What makes the label of an item show large while it is held down. */
	const holding = (item: Item) => ({
		onpointerdown: (event: PointerEvent) => hold(event, item),
		onpointerup: release,
		onpointerleave: release,
		onpointercancel: release,
		oncontextmenu: onContextMenu
	});

	$effect(() => release);
	const look = $derived(styles({ form }));
</script>

<div
	data-slot="app-shell"
	class={strip ? 'flex size-full flex-col' : look.frame()}
	bind:clientWidth={width}
	bind:clientHeight={height}
>
	<div class="invisible absolute w-4" bind:clientWidth={rem}></div>
	<div class="invisible absolute w-sidebar" bind:clientWidth={sidebar}></div>
	<!-- The rail is wider in a language with long words. -->
	<div class="invisible absolute min-w-nav px-1 text-nav font-semibold" bind:clientWidth={rail}>
		{#each destinations as { id, label } (id)}<div>{label}</div>{/each}
	</div>
	<div class="invisible absolute w-panel-min" bind:clientWidth={panelMin}></div>
	<div class="invisible absolute w-panel-max" bind:clientWidth={panelMax}></div>

	{#if strip}
		<div data-slot="app-shell-strip" class="shrink-0">{@render strip()}</div>
	{:else}
		<nav aria-label={m.shell_main_navigation()} data-form={form} class={look.nav()}>
			{#if form === 'sidebar'}
				<p class="px-3 py-2 text-base font-bold">{APP_NAME}</p>
			{/if}
			{#each destinations as destination, i (destination.id)}
				{@const isLast = i === destinations.length - 1}
				{@const hasDot = isLast && form === 'bar' && activity !== null}
				<!-- The bar has no room for these. There, Settings has a dot. -->
				{#if isLast && form !== 'bar'}
					{#if offline}
						{@const state = { form, current: false, last: true }}
						<a
							href={sectionOf('network')?.href}
							class={look.link(state)}
							draggable="false"
							{...holding({ icon: CloudOffIcon, colour: '', label: m.shell_offline() })}
						>
							<span class={look.pill(state)}><CloudOffIcon class={look.icon()} /></span>
							{m.shell_offline()}
						</a>
					{/if}
					{#if activity}
						{@const { icon: Icon, look: colour, words } = activities[activity]}
						<!-- Only the ring knows what a percentage is. -->
						{@const ring = activity === 'running' ? { percent: percentDone } : {}}
						{@const state = { form, current: false, last: !offline }}
						<button
							type="button"
							class={look.link(state)}
							onclick={onjobs}
							{...holding({ icon: Icon, colour, label: m.shell_jobs(), ...ring })}
						>
							<span class={look.pill(state)}><Icon class={look.icon({ class: colour })} {...ring} /></span>
							<span>{m.shell_jobs()}<span class="sr-only">({words})</span></span>
						</button>
					{/if}
					{@const state = { form, current: false, last: !(offline || activity) }}
					<button
						type="button"
						class={look.link(state)}
						aria-keyshortcuts={shortcuts.aria('show-help')}
						onclick={onhelp}
						{...holding({ icon: CircleQuestionMarkIcon, colour: '', label: m.help_title() })}
					>
						<span class={look.pill(state)}><CircleQuestionMarkIcon class={look.icon()} /></span>
						{m.help_title()}
					</button>
				{/if}
				{@const { icon: Icon, colour, edge } = looks[destination.id]}
				{@const state = {
					form,
					current: destination === current,
					last: isLast && form === 'bar'
				}}
				<a
					href={destination.href}
					class={look.link(state)}
					style:--tab={edge}
					aria-current={destination === current ? 'page' : undefined}
					aria-keyshortcuts={shortcuts.aria(`go-${destination.id}`)}
					draggable="false"
					{...holding({ icon: Icon, colour, label: destination.label })}
				>
					<span class={look.pill(state)}>
						<Icon class={look.icon({ class: colour })} />
						{#if hasDot}
							<span
								data-slot="app-shell-dot"
								class={[
									'absolute top-0 inset-e-2 size-2 rounded-full',
									activity === 'failed' ? 'bg-destructive' : 'bg-primary'
								]}
							></span>
						{/if}
					</span>
					<span>
						{destination.label}{#if hasDot && activity}<span class="sr-only">
								({activities[activity].words})
							</span>{/if}
					</span>
				</a>
			{/each}
		</nav>
	{/if}

	<div data-slot="app-shell-screen" class="min-h-0 min-w-0 flex-1">
		{@render children()}
	</div>

	{#if held}
		{@const { icon: Icon, colour, label, ...ring } = held}
		<!-- Screen readers read the link itself. -->
		<div
			aria-hidden="true"
			data-slot="app-shell-held"
			class="pointer-events-none fixed inset-0 z-50 grid place-content-center justify-items-center"
		>
			<div
				class="grid justify-items-center gap-3 rounded-lg bg-popover p-6 text-3xl font-semibold text-popover-foreground shadow-4"
			>
				<Icon class="size-16 {colour}" {...ring} />
				{label}
			</div>
		</div>
	{/if}
</div>

<style>
	/* The labels in the bar and the rail stop growing at 1.3 times the normal text size (NFR-A11Y-05), so what is
	   around them stops as well. Otherwise six items wouldn't fit across a phone. */
	nav[data-form='bar'],
	nav[data-form='rail'] {
		/* A long press shows the label large, not the menu of iOS for links. */
		-webkit-touch-callout: none;
		--step: min(var(--spacing-1), 5.2px);

		a,
		button {
			min-block-size: calc(12 * var(--step));
		}

		@media (pointer: coarse) {
			column-gap: calc(2 * var(--step));
		}

		:is(a, button) > span:first-child {
			inline-size: calc(12 * var(--step));
			block-size: calc(9 * var(--step));
		}

		:global(svg) {
			inline-size: calc(5 * var(--step));
			block-size: calc(5 * var(--step));
		}
	}

	/* Six items fit across a phone if each is only as wide as its label or a finger, with gaps that don't grow. */
	nav[data-form='bar'] {
		@media (pointer: coarse) {
			column-gap: 8px;
		}

		a {
			min-inline-size: 48px;
		}

		a > span:first-child {
			inline-size: 100%;
			max-inline-size: calc(12 * var(--step));
		}
	}

	/* `env()` and shadows only know left and right. */
	[data-slot='app-shell'] {
		--safe-start: env(safe-area-inset-left);
		--safe-end: env(safe-area-inset-right);
		--rail-line: -1px;
	}

	/* Edge to edge on phones: the backgrounds reach the screen's edges, the content stays inside the safe area. */
	nav[data-form='bar'] {
		padding-block-end: env(safe-area-inset-bottom);
	}

	nav[data-form='rail'] {
		box-sizing: content-box;
		padding-block: calc(var(--spacing-3) + env(safe-area-inset-top))
			calc(var(--spacing-3) + env(safe-area-inset-bottom));
		padding-inline-start: var(--safe-start);
	}

	[data-slot='app-shell-screen'] {
		padding-block-start: env(safe-area-inset-top);
		padding-inline-end: var(--safe-end);
	}

	[data-slot='app-shell-strip'] {
		padding-block-start: env(safe-area-inset-top);
		padding-inline: var(--safe-start) var(--safe-end);
		background: var(--card);
	}

	[data-slot='app-shell-strip'] + [data-slot='app-shell-screen'] {
		padding-block: 0 env(safe-area-inset-bottom);
		padding-inline-start: var(--safe-start);
	}

	nav:not([data-form='bar']) + [data-slot='app-shell-screen'] {
		padding-block-end: env(safe-area-inset-bottom);
	}

	:global([dir='rtl']) [data-slot='app-shell'] {
		--safe-start: env(safe-area-inset-right);
		--safe-end: env(safe-area-inset-left);
		--rail-line: 1px;
	}

	/* The current screen stands on an edge in its own colour, like a key. */
	nav:not([data-form='sidebar']) a[aria-current] > span:first-child,
	nav[data-form='sidebar'] a[aria-current]:not(:focus-visible) {
		box-shadow:
			inset 0 -4px 0 color-mix(in oklab, var(--tab) 70%, var(--sidebar)),
			var(--elevation-1);
	}

	/* In high contrast everything is on white or black, so lines take the place of the tints. */
	:global([data-contrast='more']) nav {
		&:not([data-form='bar']) {
			box-shadow: inset var(--rail-line) 0 0 var(--sidebar-border);
		}

		&:not([data-form='sidebar']) a[aria-current] > span:first-child,
		&[data-form='sidebar'] a[aria-current]:not(:focus-visible) {
			box-shadow: inset 0 0 0 2px var(--sidebar-foreground);
		}
	}
</style>
