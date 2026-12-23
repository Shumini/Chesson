<!--
	@component
	A setting with a few choices: its name and what it does, and a button that opens the choices.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		name: string;
		help: string;
		options: readonly { value: string; label: string }[];
		value: string;
		onchange: (value: string) => void;
	}

	let { name, help, options, value, onchange }: Props = $props();
</script>

<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
	<div class="min-w-min flex-1 basis-1/2">
		<p class="font-medium">{name}</p>
		<p class="text-muted-foreground">{help}</p>
	</div>
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button variant="outline" {...props}>
					<span class="sr-only">{m.common_name_of_setting({ name })}</span>
					{options.find((option) => option.value === value)?.label}
					<ChevronDownIcon data-icon="inline-end" />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content class="w-auto" align="end">
			<DropdownMenu.RadioGroup bind:value={() => value, onchange}>
				{#each options as option (option.value)}
					<DropdownMenu.RadioItem value={option.value} closeOnSelect>{option.label}</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>
