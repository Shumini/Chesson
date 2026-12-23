<script lang="ts">
	import { RadioGroup as RadioGroupPrimitive } from 'bits-ui';
	import { cn, type WithoutChildrenOrChild } from '#lib/utils.ts';

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: WithoutChildrenOrChild<RadioGroupPrimitive.ItemProps> = $props();
</script>

<RadioGroupPrimitive.Item
	bind:ref
	data-slot="radio-group-item"
	class={cn(
		// The circle is smaller than its target, the ::after: 28 px, and 48 px on touch screens.
		'relative size-5 shrink-0 after:absolute after:top-1/2 after:left-1/2 after:size-7 after:-translate-1/2 pointer-coarse:after:size-12 grid place-items-center rounded-full border border-input shadow-1 transition-shadow outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:border-primary',
		className
	)}
	{...restProps}
>
	{#snippet children({ checked })}
		{#if checked}
			<span class="size-3 rounded-full bg-primary"></span>
		{/if}
	{/snippet}
</RadioGroupPrimitive.Item>
