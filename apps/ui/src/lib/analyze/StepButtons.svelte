<!--
	@component
	The buttons that go through a game. The game goes to the right in every language, as in the move list.
-->
<script lang="ts">
	import ChevronFirstIcon from '@lucide/svelte/icons/chevron-first';
	import ChevronLastIcon from '@lucide/svelte/icons/chevron-last';
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import type { Snippet } from 'svelte';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Analyze } from './analyze.svelte.ts';

	interface Props {
		/** The board that they are for. */
		analyze: Pick<Analyze, 'target' | 'go'>;
		/** More buttons at the end. */
		children?: Snippet;
	}

	let { analyze, children }: Props = $props();

	const STEPS = [
		['first', 'first-move', m.analysis_first(), ChevronFirstIcon],
		['previous', 'previous-move', m.analysis_previous(), ChevronLeftIcon],
		['next', 'next-move', m.analysis_next(), ChevronRightIcon],
		['last', 'last-move', m.analysis_last(), ChevronLastIcon]
	] as const;
</script>

<div dir="ltr" class="flex flex-wrap gap-1 pointer-coarse:gap-2">
	{#each STEPS as [step, action, label, Icon] (step)}
		<Button
			variant="outline"
			class="flex-1 px-0"
			aria-label={label}
			title={label}
			aria-keyshortcuts={shortcuts.aria(action)}
			disabled={analyze.target(step) === null}
			onclick={() => analyze.go(step)}
		>
			<Icon />
		</Button>
	{/each}
	{@render children?.()}
</div>
