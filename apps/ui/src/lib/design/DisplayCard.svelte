<!--
	@component
	Text size and density on the Settings screen (FR-APP-09). Both work at once.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { MediaQuery } from 'svelte/reactivity';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { appearance, TEXT_SIZES, type Density } from './appearance.svelte.ts';

	const finger = new MediaQuery('pointer: coarse');

	const system = $derived(`System (${appearance.system}%)`);
	const textSizes = $derived([
		{ value: '', label: system },
		...TEXT_SIZES.map((percent) => ({ value: String(percent), label: `${percent}%` }))
	]);
	const densities: { value: Density; label: string }[] = [
		{ value: 'comfortable', label: 'Comfortable' },
		{ value: 'compact', label: 'Compact' }
	];
</script>

{#snippet setting(
	name: string,
	help: string,
	options: readonly { value: string; label: string }[],
	value: string,
	change: (value: string) => void
)}
	<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
		<div class="mr-auto">
			<p class="font-medium">{name}</p>
			<p class="text-muted-foreground">{help}</p>
		</div>
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>
						<span class="sr-only">{name}:</span>
						{options.find((option) => option.value === value)?.label}
						<ChevronDownIcon data-icon="inline-end" />
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content class="w-auto" align="end">
				<DropdownMenu.RadioGroup bind:value={() => value, change}>
					{#each options as option (option.value)}
						<DropdownMenu.RadioItem value={option.value} closeOnSelect>{option.label}</DropdownMenu.RadioItem>
					{/each}
				</DropdownMenu.RadioGroup>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	</div>
{/snippet}

<Card.Root>
	<Card.Header>
		<Card.Title>Display</Card.Title>
	</Card.Header>
	<Card.Content class="gap-4 compact:gap-3">
		{@render setting(
			'Text size',
			'Buttons and lists grow with the text.',
			textSizes,
			appearance.textSize === null ? '' : String(appearance.textSize),
			(value) => (appearance.textSize = value === '' ? null : Number(value))
		)}
		{#if !finger.current}
			{@render setting(
				'Density',
				'Compact shows more games at once.',
				densities,
				appearance.density,
				(value) => (appearance.density = value as Density)
			)}
		{/if}
	</Card.Content>
</Card.Root>
