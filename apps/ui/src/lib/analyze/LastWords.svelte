<!--
	@component
	What the engine wrote before it stopped, for who wants to know why (NFR-REL-02).
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { m } from '#lib/paraglide/messages.js';

	let { lines }: { lines: readonly string[] } = $props();
</script>

{#if lines.length > 0}
	<details class="group w-full min-w-0">
		<summary
			class="flex min-h-7 cursor-pointer items-center gap-1 rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
		>
			{m.engine_last_words()}
			<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
		</summary>
		<pre dir="ltr" class="overflow-x-auto rounded-sm bg-muted p-2 font-mono text-xs">{lines.join('\n')}</pre>
	</details>
{/if}
