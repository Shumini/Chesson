<script lang="ts" module>
	import { type VariantProps, tv } from 'tailwind-variants';

	// A badge that is a link is smaller than its target, the ::after: 28 px, and 48 px on touch screens.
	const target =
		'[a]:relative [a]:overflow-visible [a]:after:absolute [a]:after:top-1/2 [a]:after:left-1/2 [a]:after:h-7 [a]:after:w-full [a]:after:min-w-7 [a]:after:-translate-1/2 pointer-coarse:[a]:after:h-12 pointer-coarse:[a]:after:min-w-12';

	export const badgeVariants = tv({
		base: [
			target,
			'h-5 gap-1 rounded-full border border-transparent px-2 text-xs font-medium transition-all has-data-[icon=inline-end]:pr-1 has-data-[icon=inline-start]:pl-1 [&>svg]:size-3! group/badge inline-flex w-fit shrink-0 items-center justify-center overflow-hidden whitespace-nowrap focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 [&>svg]:pointer-events-none'
		],
		variants: {
			variant: {
				default: 'bg-primary text-primary-foreground [a]:hover:bg-primary-hover',
				secondary: 'bg-secondary text-secondary-foreground [a]:hover:bg-secondary/80',
				destructive:
					'bg-destructive/10 [a]:hover:bg-destructive/20 focus-visible:ring-destructive text-destructive',
				outline: 'border-border text-foreground [a]:hover:bg-muted [a]:hover:text-muted-foreground',
				ghost: 'hover:bg-muted hover:text-muted-foreground dark:hover:bg-muted/50',
				link: 'text-primary-ink underline-offset-4 hover:underline'
			}
		},
		defaultVariants: {
			variant: 'default'
		}
	});

	export type BadgeVariant = VariantProps<typeof badgeVariants>['variant'];
</script>

<script lang="ts">
	import { cn, type WithElementRef } from '#lib/utils.ts';
	import type { HTMLAnchorAttributes } from 'svelte/elements';

	let {
		ref = $bindable(null),
		href,
		class: className,
		variant = 'default',
		children,
		...restProps
	}: WithElementRef<HTMLAnchorAttributes> & {
		variant?: BadgeVariant;
	} = $props();
</script>

<svelte:element
	this={href ? 'a' : 'span'}
	bind:this={ref}
	data-slot="badge"
	{href}
	class={cn(badgeVariants({ variant }), className)}
	{...restProps}
>
	{@render children?.()}
</svelte:element>
