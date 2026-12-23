<!--
	@component
	A setting that is on or off: its name and what it does, and a switch.
-->
<script lang="ts">
	import { Switch } from '#lib/components/ui/switch/index.ts';

	interface Props {
		name: string;
		help: string;
		checked: boolean;
		disabled?: boolean;
		onchange: (checked: boolean) => void;
	}

	let { name, help, checked, disabled = false, onchange }: Props = $props();

	const id = $props.id();
</script>

<!-- With large text in a small window, the switch goes below. -->
<div class="flex flex-wrap items-center justify-end gap-x-4 gap-y-2">
	<div class="min-w-min flex-1 basis-1/2">
		<label for={id} class="font-medium">{name}</label>
		<p id="{id}-help" class="text-muted-foreground">{help}</p>
	</div>
	<Switch {id} aria-describedby="{id}-help" {disabled} bind:checked={() => checked, onchange} />
</div>
