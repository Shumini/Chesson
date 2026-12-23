<script lang="ts">
	// svelte-sonner animates at 400 ms, off the motion scale: https://github.com/Shumini/Chesson/issues/8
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
		// svelte-sonner hard-codes the description colour per theme; `!` lets the token win.
		classes: { description: 'text-muted-foreground!' }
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

		@media (height < 480px) {
			--width: var(--width-panel-min-short) !important;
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

	/* Its own buttons are 24 px tall. */
	:global([data-sonner-toast] [data-button]) {
		font-size: var(--text-xs) !important;
		block-size: var(--height-7) !important;

		@media (pointer: coarse) {
			block-size: var(--spacing-12) !important;
			min-inline-size: var(--spacing-12);
		}
	}
</style>
