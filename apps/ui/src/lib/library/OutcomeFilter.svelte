<!--
	@component
	Lists only the games that the player won, drew or lost. One of the choices is always on, so a press on another one
	takes its place. A choice without games can't be pressed, except "All".
-->
<script lang="ts">
	import { RadioGroup } from 'bits-ui';
	import type { OutcomeCountsDto as OutcomeCounts, OutcomeDto as Outcome } from '#lib/bindings.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { OUTCOMES } from './format.ts';
	import { games } from './report.ts';

	interface Props {
		value: Outcome | null;
		/** How many games each choice leaves. `null` until they are counted. */
		counts: OutcomeCounts | null;
		onchange: (value: Outcome | null) => void;
	}

	let { value, counts, onchange }: Props = $props();

	const ALL = 'all';
	const outcomes = Object.keys(OUTCOMES) as Outcome[];
</script>

{#snippet choice(name: Outcome | typeof ALL, label: string)}
	<RadioGroup.Item
		value={name}
		disabled={name !== ALL && name !== value && counts?.[name] === 0}
		data-slot="outcome-choice"
		data-outcome={name === ALL ? undefined : name}
		title={counts ? games(counts[name]) : undefined}
		class={[
			'flex min-h-8 flex-1 items-center justify-center gap-1 rounded-md px-2 text-sm font-semibold whitespace-nowrap text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50 data-[state=checked]:text-foreground data-[state=checked]:shadow-lip-tab pointer-coarse:min-h-12 pointer-coarse:min-w-12',
			name === ALL ? 'data-[state=checked]:bg-tile' : 'data-[state=checked]:bg-(--outcome)'
		]}
	>
		{#if name !== ALL}
			<span class="size-2 shrink-0 rounded-full bg-(--outcome-ink)"></span>
		{/if}
		{label}
	</RadioGroup.Item>
{/snippet}

<RadioGroup.Root
	aria-label={m.games_result()}
	orientation="horizontal"
	bind:value={() => value ?? ALL, (chosen) => onchange(chosen === ALL ? null : (chosen as Outcome))}
	class="flex flex-wrap rounded-lg bg-muted p-1 pointer-coarse:gap-2"
>
	{@render choice(ALL, m.games_all())}
	{#each outcomes as outcome (outcome)}{@render choice(outcome, OUTCOMES[outcome])}{/each}
</RadioGroup.Root>

<style>
	/* The edge under the chosen one is of the same colour as the cards. */
	:global([data-slot='outcome-choice'][data-outcome]) {
		--edge: var(--outcome-lip);
	}
</style>
