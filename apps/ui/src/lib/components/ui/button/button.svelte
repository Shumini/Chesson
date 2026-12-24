<script lang="ts" module>
	import { type VariantProps, tv } from 'tailwind-variants';
	import { cn, type WithElementRef } from '#lib/utils.ts';
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';

	export const buttonVariants = tv({
		base: "focus-visible:border-ring focus-visible:ring-ring aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive dark:aria-invalid:border-destructive/50 rounded-md border border-transparent bg-clip-padding text-sm font-bold focus-visible:ring-3 aria-invalid:ring-3 aria-busy:cursor-progress [&_svg:not([class*='size-'])]:size-4 group/button inline-flex max-w-full shrink-0 items-center justify-center transition-all duration-80 outline-none select-none pointer-coarse:min-h-12 pointer-coarse:min-w-12 disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0",
		variants: {
			variant: {
				default:
					'relative border-0 bg-primary pb-1 text-primary-foreground focus-visible:ring-offset-2 focus-visible:ring-offset-background shadow-lip-primary hover:bg-primary-hover active:not-aria-[haspopup]:not-aria-busy:press-sink active:not-aria-[haspopup]:not-aria-busy:shadow-lip-primary-pressed',
				outline:
					'relative border-0 bg-face pb-1 hover:bg-face-hover aria-expanded:bg-face-hover shadow-lip-secondary active:not-aria-[haspopup]:not-aria-busy:press-sink active:not-aria-[haspopup]:not-aria-busy:shadow-lip-secondary-pressed',
				secondary:
					'relative border-0 bg-secondary pb-1 text-secondary-foreground shadow-lip-secondary hover:bg-secondary/80 active:not-aria-[haspopup]:not-aria-busy:press-sink active:not-aria-[haspopup]:not-aria-busy:shadow-lip-secondary-pressed aria-expanded:bg-secondary aria-expanded:text-secondary-foreground',
				ghost:
					'hover:bg-muted hover:text-foreground active:not-aria-[haspopup]:not-aria-busy:translate-y-px dark:hover:bg-muted/50 aria-expanded:bg-muted aria-expanded:text-foreground',
				destructive:
					'bg-destructive/10 hover:bg-destructive/20 focus-visible:ring-destructive text-destructive focus-visible:border-destructive/40 active:not-aria-[haspopup]:not-aria-busy:translate-y-px',
				link: 'text-primary-ink underline-offset-4 hover:underline'
			},
			size: {
				default:
					'min-h-9 gap-2 px-3 in-data-[slot=button-group]:rounded-md has-data-[icon=inline-end]:pe-2 has-data-[icon=inline-start]:ps-2',
				xs: "min-h-7 gap-1 px-2 text-xs in-data-[slot=button-group]:rounded-md has-data-[icon=inline-end]:pe-1 has-data-[icon=inline-start]:ps-1 [&_svg:not([class*='size-'])]:size-3",
				lg: 'min-h-10 gap-2 px-4 has-data-[icon=inline-end]:pe-3 has-data-[icon=inline-start]:ps-3',
				icon: 'size-9',
				'icon-xs': 'size-7 in-data-[slot=button-group]:rounded-md',
				'icon-lg': 'size-10'
			}
		},
		compoundVariants: [
			// Too small for an edge and a shadow: it stays flat, and a line shows that it is on.
			{
				variant: ['default', 'outline', 'secondary'],
				size: 'icon-xs',
				class:
					'border pb-0 shadow-none aria-pressed:border-input active:not-aria-[haspopup]:not-aria-busy:shadow-none'
			}
		],
		defaultVariants: {
			variant: 'default',
			size: 'default'
		}
	});

	export type ButtonVariant = VariantProps<typeof buttonVariants>['variant'];
	export type ButtonSize = VariantProps<typeof buttonVariants>['size'];

	export type ButtonProps = WithElementRef<HTMLButtonAttributes> &
		WithElementRef<HTMLAnchorAttributes> & {
			variant?: ButtonVariant;
			size?: ButtonSize;
			/**
			 * Shows a spinner and marks the button busy while its action runs. The button keeps
			 * focus and its label; activation is ignored until loading ends.
			 */
			loading?: boolean;
		};
</script>

<script lang="ts">
	let {
		class: className,
		variant = 'default',
		size = 'default',
		ref = $bindable(null),
		href = undefined,
		type = 'button',
		disabled,
		loading = false,
		onclick,
		children,
		...restProps
	}: ButtonProps = $props();

	function handleClick(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
		if (loading) {
			event.preventDefault();
			return;
		}
		onclick?.(event);
	}
</script>

{#snippet content()}
	{#if loading}
		<Loader2Icon class="animate-spin" aria-hidden="true" data-icon="inline-start" />
	{/if}
	{@render children?.()}
{/snippet}

{#if href}
	<a
		bind:this={ref}
		data-slot="button"
		class={cn(buttonVariants({ variant, size }), className)}
		href={disabled ? undefined : href}
		aria-disabled={disabled}
		role={disabled ? 'link' : undefined}
		tabindex={disabled ? -1 : undefined}
		{onclick}
		{...restProps}
	>
		{@render content()}
	</a>
{:else}
	<button
		bind:this={ref}
		data-slot="button"
		class={cn(buttonVariants({ variant, size }), className)}
		{type}
		{disabled}
		aria-busy={loading || undefined}
		aria-disabled={loading || undefined}
		onclick={handleClick}
		{...restProps}
	>
		{@render content()}
	</button>
{/if}
