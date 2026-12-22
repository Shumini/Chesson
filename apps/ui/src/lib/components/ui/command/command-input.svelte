<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import * as InputGroup from '#lib/components/ui/input-group/index.ts';
	import SearchIcon from '@lucide/svelte/icons/search';
	import { cn } from '#lib/utils.ts';

	let {
		ref = $bindable(null),
		class: className,
		value = $bindable(''),
		...restProps
	}: CommandPrimitive.InputProps = $props();
</script>

<div data-slot="command-input-wrapper" class="p-1 pb-0">
	<InputGroup.Root class="h-8! rounded-sm! shadow-none! *:data-[slot=input-group-addon]:pl-2!">
		<CommandPrimitive.Input
			{value}
			data-slot="command-input"
			class={cn('w-full text-sm outline-hidden disabled:cursor-not-allowed disabled:opacity-50', className)}
			{...restProps}
		>
			{#snippet child({ props })}
				<!-- Bits UI names the viewport inside the list. A combobox controls the listbox itself. -->
				<InputGroup.Input
					{...props}
					aria-controls={(restProps['aria-controls'] ?? props['aria-controls']) as string}
					bind:value
					bind:ref
				/>
			{/snippet}
		</CommandPrimitive.Input>
		<InputGroup.Addon>
			<SearchIcon class="size-4 shrink-0 opacity-50" />
		</InputGroup.Addon>
	</InputGroup.Root>
</div>
