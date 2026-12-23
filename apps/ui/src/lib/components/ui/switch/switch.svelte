<script lang="ts">
	import { Switch as SwitchPrimitive } from 'bits-ui';
	import { cn, type WithoutChildrenOrChild } from '#lib/utils.ts';

	let {
		ref = $bindable(null),
		checked = $bindable(false),
		class: className,
		...restProps
	}: WithoutChildrenOrChild<SwitchPrimitive.RootProps> = $props();
</script>

<SwitchPrimitive.Root
	bind:ref
	bind:checked
	data-slot="switch"
	class={cn(
		// The switch is lower than its target, the ::after: 28 px, and 48 px on touch screens.
		'relative inline-flex h-6 w-12 shrink-0 items-center rounded-full border border-input bg-muted px-1 transition-colors outline-none after:absolute after:inset-x-0 after:top-1/2 after:h-7 after:-translate-y-1/2 focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 data-checked:justify-end data-checked:border-primary data-checked:bg-primary pointer-coarse:after:h-12',
		className
	)}
	{...restProps}
>
	<SwitchPrimitive.Thumb
		data-slot="switch-thumb"
		class="size-4 rounded-full bg-muted-foreground transition-colors data-checked:bg-primary-foreground"
	/>
</SwitchPrimitive.Root>
