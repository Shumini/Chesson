<!--
	@component
	The frame of Settings (FR-APP-09): the index of the sections, and the one that is open. Where there is room for both,
	the index stands beside the section and stays in view. Otherwise Settings opens with the index alone, and a section
	has a link back to it.
-->
<script lang="ts">
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import ChessKnightIcon from '@lucide/svelte/icons/chess-knight';
	import CpuIcon from '@lucide/svelte/icons/cpu';
	import HardDriveIcon from '@lucide/svelte/icons/hard-drive';
	import InfoIcon from '@lucide/svelte/icons/info';
	import KeyboardIcon from '@lucide/svelte/icons/keyboard';
	import MonitorIcon from '@lucide/svelte/icons/monitor';
	import UserRoundIcon from '@lucide/svelte/icons/user-round';
	import Volume2Icon from '@lucide/svelte/icons/volume-2';
	import WifiIcon from '@lucide/svelte/icons/wifi';
	import type { Component, Snippet } from 'svelte';
	import { tv } from 'tailwind-variants';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { BAR_BELOW } from '#lib/shell/navigation.ts';
	import { sectionOf, sections, type Section, type SectionId } from './sections.ts';

	interface Props {
		/** The section that the address names. */
		section?: Section;
		/** Opens a section in place of the bare address, because beside the index there is always one. */
		onopen: (section: Section) => void;
		/** What is in a section. Its first `h2` is the section's heading. */
		children: Snippet<[SectionId]>;
	}

	let { section, onopen, children }: Props = $props();

	const icons: Record<SectionId, Component<{ class?: string }>> = {
		profile: UserRoundIcon,
		display: MonitorIcon,
		board: ChessKnightIcon,
		sounds: Volume2Icon,
		shortcuts: KeyboardIcon,
		engine: CpuIcon,
		network: WifiIcon,
		data: HardDriveIcon,
		about: InfoIcon
	};

	const entry = tv({
		base: 'relative flex items-center gap-3 rounded-md px-3 outline-none select-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12',
		variants: {
			isWide: { true: 'min-h-9 text-sm font-medium', false: 'min-h-12' },
			isOpen: { true: 'bg-tile font-semibold', false: 'hover:bg-sidebar-accent' }
		},
		compoundVariants: [{ isWide: true, isOpen: false, class: 'text-muted-foreground hover:text-foreground' }]
	});

	const uid = $props.id();
	let screen = $state<HTMLElement>();
	let windowWidth = $state(0);
	let width = $state(0);
	/** The width in px that both need at this text size. */
	let widthOfBoth = $state(0);

	const isWide = $derived(windowWidth >= BAR_BELOW && widthOfBoth > 0 && width >= widthOfBoth);
	const shown = $derived(
		section ?? (isWide ? (sectionOf(remembered.settingsSection) ?? sections[0]) : undefined)
	);

	/** The section that opens without being chosen. */
	let unasked: Section | undefined;
	$effect(() => {
		if (section || !shown) return;
		unasked = shown;
		onopen(shown);
	});

	let before: Section | undefined;
	/**
	 * To be called after every navigation to Settings, also to the section that is open already. The focus follows the
	 * player's choice to the heading, and goes back with them to the list.
	 */
	export function arrive() {
		if (section) {
			remembered.settingsSection = section.id;
			if (section !== unasked) focusSection();
			unasked = undefined;
		} else if (before && !isWide) {
			screen?.querySelector<HTMLElement>(`nav a[href="${before.href}"]`)?.focus();
		}
		before = section;
	}

	function focusSection() {
		const pane = screen?.querySelector<HTMLElement>('section');
		// There may be no heading yet while what is in the section is being read.
		const target = pane?.querySelector<HTMLElement>('h2') ?? pane;
		if (!target) return;
		target.tabIndex = -1;
		target.focus();
	}
</script>

<svelte:window bind:innerWidth={windowWidth} />

<main
	bind:this={screen}
	bind:clientWidth={width}
	class={['relative size-full overflow-hidden', isWide && 'grid grid-cols-settings grid-rows-1']}
>
	<!-- It can be wider than the screen, which then cuts it off. -->
	<div class="invisible absolute w-settings-both" bind:clientWidth={widthOfBoth}></div>
	{#if isWide || !shown}
		<nav
			aria-labelledby="{uid}-title"
			class={['overflow-y-auto', isWide ? 'border-e p-3' : 'mx-auto size-full max-w-xl p-4 sm:p-6']}
		>
			<h1 id="{uid}-title" class={['text-2xl font-bold', isWide ? 'px-3 pt-1 pb-3' : 'pb-4']}>
				{m.screen_settings()}
			</h1>
			<ul class={['grid gap-1 pointer-coarse:gap-2', !isWide && 'rounded-lg bg-card p-2 shadow-2']}>
				{#each sections as item (item.id)}
					{@const Icon = icons[item.id]}
					{@const isOpen = item === shown}
					<li>
						<a
							href={item.href}
							class={entry({ isWide, isOpen })}
							aria-current={isOpen ? 'page' : undefined}
							draggable="false"
						>
							{#if isOpen}
								<span class="absolute inset-s-0 inset-y-2 w-1 rounded-full bg-primary"></span>
							{/if}
							<Icon class="size-5 shrink-0" />
							<span class="min-w-0">{item.label}</span>
							{#if !isWide}
								<ChevronRightIcon class="ms-auto size-5 shrink-0 text-muted-foreground rtl:rotate-180" />
							{/if}
						</a>
					</li>
				{/each}
			</ul>
		</nav>
	{/if}
	{#if shown}
		<!-- Each section starts at its top. What is hidden in it, for screen readers only, scrolls with it. -->
		{#key shown}
			<section aria-label={shown.label} class="relative size-full min-w-0 overflow-y-auto">
				<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 p-4 md:p-6 compact:gap-3">
					{#if !isWide}
						<Button href="/settings" variant="ghost" class="self-start">
							<ChevronLeftIcon data-icon="inline-start" class="rtl:rotate-180" />
							{m.settings_all()}
						</Button>
					{/if}
					{@render children(shown.id)}
				</div>
			</section>
		{/key}
	{/if}
</main>

<style>
	/* The heading takes the focus when its section opens. The ring keeps off its words. */
	section :global(h2:focus-visible) {
		inline-size: fit-content;
		border-radius: var(--radius-sm);
		outline: 2px solid var(--ring);
		outline-offset: var(--spacing-1);
	}

	/* In high contrast a line takes the place of the tint, as in the main navigation. */
	:global([data-contrast='more']) a[aria-current]:not(:focus-visible) {
		box-shadow: inset 0 0 0 2px var(--foreground);
	}
</style>
