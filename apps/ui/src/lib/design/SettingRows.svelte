<!--
	@component
	Settings one under the other, with a line between them, which leads the eye from a name to its control in a wide window.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		/** Each element is a row. */
		children: Snippet;
	}

	let { children }: Props = $props();
</script>

<div class="-my-3 divide-y *:py-3 compact:-my-2 compact:*:py-2">
	{@render children()}
</div>
