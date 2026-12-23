<script lang="ts">
	import type { HTMLProgressAttributes } from 'svelte/elements';

	let { ...restProps }: HTMLProgressAttributes = $props();
</script>

<progress data-slot="progress" {...restProps}></progress>

<style>
	progress {
		appearance: none;
		inline-size: 100%;
		block-size: var(--spacing-2);
		border: 0;
		border-radius: var(--radius-sm);
		overflow: hidden;
		background: var(--muted);

		&::-webkit-progress-bar {
			background: var(--muted);
		}

		&::-webkit-progress-value {
			background: var(--primary);
		}

		&::-moz-progress-bar {
			background: var(--primary);
		}
	}
</style>
