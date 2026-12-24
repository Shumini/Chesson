<!--
	@component
	A sentence with moves in it, drawn in figurine notation (FR-UI-04). Make the moves with `inSentence`: they read from
	left to right in every language.
-->
<script lang="ts">
	import San from './San.svelte';
	import { partsOf } from './sentence.ts';

	interface Props {
		text: string;
	}

	let { text }: Props = $props();
</script>

{#each partsOf(text) as part, i (i)}{#if part.isMove}<bdi dir="ltr" class="font-semibold whitespace-nowrap">
			<San text={part.text} />
		</bdi>{:else}{part.text}{/if}{/each}
