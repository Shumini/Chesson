<!--
	@component
	The keys of a shortcut, side by side.
-->
<script lang="ts">
	import { Kbd, KbdGroup } from '#lib/components/ui/kbd/index.ts';

	interface Props {
		/** As they are written on the keyboard. */
		keys: string[];
	}

	let { keys }: Props = $props();
</script>

<KbdGroup>
	{#each keys as key (key)}
		<Kbd>{key}</Kbd>
	{/each}
</KbdGroup>
