<!--
	@component
	A question with a few short answers side by side, of which one is always chosen.
-->
<script lang="ts" generics="T extends string">
	import { RadioGroup } from 'bits-ui';

	interface Props {
		/** The question. */
		label: string;
		help?: string;
		options: { value: T; label: string }[];
		value: T;
	}

	let { label, help, options, value = $bindable() }: Props = $props();

	const id = $props.id();
</script>

<div class="grid gap-2">
	<div>
		<p id="{id}-label" class="font-semibold">{label}</p>
		{#if help}<p id="{id}-help" class="text-sm text-muted-foreground">{help}</p>{/if}
	</div>
	<RadioGroup.Root
		aria-labelledby="{id}-label"
		aria-describedby={help ? `${id}-help` : undefined}
		orientation="horizontal"
		bind:value={() => value, (chosen) => (value = chosen as T)}
		class={[
			'gap-1 rounded-lg bg-muted p-1 pointer-coarse:gap-2',
			// Four answers stand in two rows of two where one row is too narrow, not in three and one.
			options.length === 4 ? 'grid grid-cols-2 sm:grid-cols-4' : 'flex flex-wrap'
		]}
	>
		{#each options as option (option.value)}
			<RadioGroup.Item
				value={option.value}
				class="min-h-9 flex-1 rounded-md px-2 text-sm font-semibold text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring data-[state=checked]:bg-tile data-[state=checked]:text-foreground data-[state=checked]:shadow-lip-tab pointer-coarse:min-h-12"
			>
				{option.label}
			</RadioGroup.Item>
		{/each}
	</RadioGroup.Root>
</div>
