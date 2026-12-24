<!--
	@component
	Lists only the games of one kind of time control, such as blitz, or of one exact time in it, with the seconds that
	each move adds: `3+2`. Only what the library has is in the menu.
-->
<script lang="ts">
	import { DropdownMenu as MenuPrimitive } from 'bits-ui';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { SpeedDto as Speed, TimeCountsDto as TimeCounts } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { SPEEDS, formatCount, formatTimeControl } from './format.ts';
	import SpeedIcon from './SpeedIcon.svelte';

	interface Props {
		speed: Speed | null;
		/** The exact time, as a PGN `TimeControl` tag. */
		pace: string | null;
		/** How many games each choice leaves. `null` until they are counted. */
		counts: TimeCounts | null;
		onchange: (speed: Speed | null, pace: string | null) => void;
	}

	let { speed, pace, counts, onchange }: Props = $props();

	const value = $derived([speed, pace].filter((part) => part !== null).join(' '));

	function choose(chosen: string) {
		const [speed, pace] = chosen.split(' ');
		onchange((speed || null) as Speed | null, pace ?? null);
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<Button size="lg" variant="outline" {...props}>
				<span class="sr-only">{m.common_name_of_setting({ name: m.games_speed() })}</span>
				{#if speed}
					<SpeedIcon {speed} />
					{SPEEDS[speed]}
				{:else}
					{m.games_any_time()}
				{/if}
				{#if pace}<span dir="auto" class="tabular-nums">{formatTimeControl(pace)}</span>{/if}
				<ChevronDownIcon data-icon="inline-end" />
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-auto max-w-(--bits-dropdown-menu-content-available-width)">
		<DropdownMenu.RadioGroup aria-label={m.games_speed()} bind:value={() => value, choose}>
			<DropdownMenu.RadioItem value="" closeOnSelect>
				{m.games_any_time()}
				{#if counts}
					<span class="text-muted-foreground tabular-nums">{formatCount(counts.all)}</span>
				{/if}
			</DropdownMenu.RadioItem>
			{#each counts?.speeds ?? [] as { speed: kind, games, paces } (kind)}
				<div class="flex flex-wrap items-center gap-x-2 border-t border-border py-1">
					<DropdownMenu.RadioItem
						value={kind}
						closeOnSelect
						disabled={games === 0 && value !== kind}
						class="w-time-kind max-w-full"
					>
						<SpeedIcon speed={kind} />
						{SPEEDS[kind]}
						<span class="text-muted-foreground tabular-nums">{formatCount(games)}</span>
					</DropdownMenu.RadioItem>
					<!-- Under the kind where there is no room beside it. -->
					<div class="flex min-w-time-choices flex-1 flex-wrap gap-1 pointer-coarse:gap-2">
						{#each paces as { pace: exact, games } (exact)}
							{@const choice = `${kind} ${exact}`}
							<MenuPrimitive.RadioItem
								value={choice}
								closeOnSelect
								disabled={games === 0 && value !== choice}
								class="flex min-h-7 min-w-12 cursor-default items-center justify-center rounded-sm bg-muted px-2 text-sm tabular-nums outline-none data-disabled:pointer-events-none data-disabled:opacity-50 data-highlighted:bg-accent data-highlighted:text-accent-foreground data-highlighted:ring-2 data-highlighted:ring-ring data-[state=checked]:bg-primary data-[state=checked]:font-semibold data-[state=checked]:text-primary-foreground pointer-coarse:min-h-12"
							>
								<span dir="auto">{formatTimeControl(exact)}</span>
							</MenuPrimitive.RadioItem>
						{/each}
					</div>
				</div>
			{/each}
		</DropdownMenu.RadioGroup>
		<p class="border-t border-border px-2 py-2 text-sm text-muted-foreground">{m.games_time_help()}</p>
	</DropdownMenu.Content>
</DropdownMenu.Root>
