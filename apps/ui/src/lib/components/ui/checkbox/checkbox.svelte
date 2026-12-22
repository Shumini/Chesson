<script lang="ts">
	import { Checkbox as CheckboxPrimitive } from 'bits-ui';
	import CheckIcon from '@lucide/svelte/icons/check';
	import { cn, type WithoutChildrenOrChild } from '#lib/utils.ts';

	let {
		ref = $bindable(null),
		checked = $bindable(false),
		class: className,
		...restProps
	}: WithoutChildrenOrChild<CheckboxPrimitive.RootProps> = $props();
</script>

<CheckboxPrimitive.Root
	bind:ref
	bind:checked
	data-slot="checkbox"
	class={cn(
		// The box is smaller than its target, the ::after: 28 px, and 48 px on touch screens.
		'relative size-5 shrink-0 after:absolute after:top-1/2 after:left-1/2 after:size-7 after:-translate-1/2 pointer-coarse:after:size-12 rounded-sm border border-input shadow-1 transition-shadow outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 data-checked:border-primary data-checked:bg-primary data-checked:text-primary-foreground',
		className
	)}
	{...restProps}
>
	{#snippet children({ checked })}
		{#if checked}
			<CheckIcon class="mx-auto size-3.5" aria-hidden="true" />
		{/if}
	{/snippet}
</CheckboxPrimitive.Root>
