<script lang="ts">
	import { mode } from 'mode-watcher';
	import { Toaster as Sonner, type ToasterProps as SonnerProps } from 'svelte-sonner';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import OctagonXIcon from '@lucide/svelte/icons/octagon-x';
	import InfoIcon from '@lucide/svelte/icons/info';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import { m } from '#lib/paraglide/messages.js';

	let { ...restProps }: SonnerProps = $props();
</script>

<Sonner
	theme={mode.current}
	containerAriaLabel={m.common_messages()}
	class="toaster group"
	style="--normal-bg: var(--popover); --normal-text: var(--popover-foreground); --normal-border: var(--border); --border-radius: var(--radius-md);"
	toastOptions={{
		// svelte-sonner hard-codes these colours per theme; `!` lets the tokens win.
		classes: {
			description: 'text-muted-foreground!',
			actionButton:
				'rounded-sm! bg-primary! px-3! font-bold! text-primary-foreground! hover:bg-primary-hover!',
			cancelButton:
				'rounded-sm! bg-secondary! px-3! font-bold! text-secondary-foreground! hover:bg-secondary/80!'
		}
	}}
	{...restProps}
>
	{#snippet loadingIcon()}
		<Loader2Icon class="size-4 animate-spin" />
	{/snippet}
	{#snippet successIcon()}
		<CircleCheckIcon class="size-4" />
	{/snippet}
	{#snippet errorIcon()}
		<OctagonXIcon class="size-4" />
	{/snippet}
	{#snippet infoIcon()}
		<InfoIcon class="size-4" />
	{/snippet}
	{#snippet warningIcon()}
		<TriangleAlertIcon class="size-4" />
	{/snippet}
</Sonner>

<style>
	/* A message is as wide as the narrowest panel beside a board, so it never covers a square (FR-UI-02).
	   svelte-sonner sets its own width inline; `!important` lets the token win. */
	:global([data-sonner-toaster]) {
		--width: var(--width-panel-min) !important;
		font-family: inherit !important;

		@media (height < 480px) {
			--width: var(--width-panel-min-short) !important;
		}
	}

	/* Its own times are not on the motion scale. With reduced motion nothing moves (`app.css`), so that rule has to win. */
	@media (prefers-reduced-motion: no-preference) {
		:global([data-sonner-toaster]),
		:global([data-sonner-toast]) {
			transition-duration: var(--duration-slow) !important;
		}

		:global([data-sonner-toast] :is([data-title], [data-description], [data-icon], [data-content], button)) {
			transition-duration: var(--duration-fast) !important;
		}
	}

	/* It only knows left and right. Messages are at the end of the lines, in the corner of the panel (NFR-I18N-04). */
	:global([dir='rtl'] [data-sonner-toaster][data-x-position='right']) {
		right: auto;
		left: var(--offset-right);

		@media (max-width: 600px) {
			right: var(--mobile-offset-left);
			left: var(--mobile-offset-right);
		}
	}

	/* Its own sizes are in px, which don't follow the text size. */
	:global([data-sonner-toast][data-styled='true']) {
		font-size: var(--text-sm) !important;
		box-shadow: var(--elevation-3) !important;

		&:focus-visible {
			box-shadow:
				0 0 0 3px var(--ring),
				var(--elevation-3) !important;
		}
	}

	/* Buttons are below the text. Beside it, where they were, they leave it no room. */
	:global([data-sonner-toast]:has([data-button])) {
		flex-wrap: wrap !important;
		gap: var(--spacing-2) !important;
	}

	:global([data-sonner-toast]:has([data-button]) [data-content]) {
		/* All of the line, but for the icon. */
		flex: 1 1 calc(100% - var(--spacing-8)) !important;
	}

	/* Both would move to the end of the line on their own, and apart. */
	:global([data-sonner-toast] [data-button] ~ [data-button]) {
		margin-inline: 0 !important;
	}

	/* Its own buttons are 24 px tall. */
	:global([data-sonner-toast] [data-button]) {
		font-size: var(--text-xs) !important;
		block-size: var(--height-7) !important;

		&:focus-visible {
			box-shadow:
				0 0 0 2px var(--popover),
				0 0 0 5px var(--ring) !important;
		}

		@media (pointer: coarse) {
			block-size: var(--spacing-12) !important;
			min-inline-size: var(--spacing-12);
		}
	}
</style>
