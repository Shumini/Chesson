<!--
	@component
	The icon of jobs that run: a ring that fills with their progress. It stands still in between, because one that turns
	has the page drawn anew all the time, which took a whole core on a computer without a graphics card (#141).
-->
<script lang="ts">
	interface Props {
		/** How much is done, in percent. `null` while that can't be told. */
		percent?: number | null;
		class?: string;
	}

	let { percent = null, class: className }: Props = $props();
</script>

<!-- As thick as the lines of the other icons, and as big as the circles among them. -->
<svg
	data-slot="jobs-ring"
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width="2"
	aria-hidden="true"
	class={className}
>
	{#if percent === null}
		<circle cx="12" cy="12" r="10" pathLength="100" stroke-dasharray="4 8.5" />
	{:else}
		<circle cx="12" cy="12" r="10" class="opacity-30" />
		<circle
			cx="12"
			cy="12"
			r="10"
			pathLength="100"
			stroke-dasharray="{percent} 100"
			transform="rotate(-90 12 12)"
		/>
	{/if}
</svg>
