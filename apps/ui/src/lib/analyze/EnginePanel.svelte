<!--
	@component
	What the engine says about the position on the board: the best lines with their evaluation, the depth and the speed
	(FR-ANA-01), a switch, and how much of it is shown.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import PlayIcon from '@lucide/svelte/icons/play';
	import SwordsIcon from '@lucide/svelte/icons/swords';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Switch } from '#lib/components/ui/switch/index.ts';
	import type { EngineView } from '#lib/layout/remembered.svelte.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Analysis } from './analyze.svelte.ts';
	import { formatScore, formatSpeed } from './score.ts';

	interface Props {
		/** `null` until the engine says something about the position on the board. */
		news: Analysis | null;
		view: EngineView;
		/** Show what the other side threatens. */
		threat: boolean;
		/** There is no threat to look for, because the side to move is in check. */
		nothingToFind?: boolean;
		/** Why the engine could not be asked. */
		error?: string | null;
		onview: (view: EngineView) => void;
		onthreat: (threat: boolean) => void;
		/** Asks the engine about the position again. */
		onretry: () => void;
	}

	let {
		news,
		view,
		threat,
		nothingToFind = false,
		error = null,
		onview,
		onthreat,
		onretry
	}: Props = $props();

	const uid = $props.id();
	const LINES = [1, 2, 3, 4, 5];
	const failures = {
		illegal: m.engine_failed_illegal(),
		notStarted: m.engine_failed_not_started(),
		crashed: m.engine_failed_crashed(),
		silent: m.engine_failed_silent()
	};

	const failed = $derived(news?.state.kind === 'failed' ? news.state : null);
	const lines = $derived(news?.lines ?? []);

	/** Said below the switch: how far the engine is, or why there is nothing to see. */
	const status = $derived.by(() => {
		if (!view.on) return m.engine_off();
		if (nothingToFind) return m.engine_nothing_threatened();
		switch (news?.state.kind) {
			case 'starting':
				return m.engine_starting();
			case 'gameOver':
				return m.analysis_game_over();
			case 'timeUp':
				return joined([m.engine_depth({ depth: news.depth }), m.engine_time_up()]);
			case 'thinking':
			case 'finished':
			case 'stopped':
				if (news.depth > 0)
					return joined([
						m.engine_depth({ depth: news.depth }),
						m.engine_speed({ speed: formatSpeed(news.nodesPerSecond) })
					]);
		}
		return m.engine_thinking();
	});
</script>

<section aria-labelledby="{uid}-title" class="grid grid-cols-1 gap-1">
	<div class="flex flex-wrap items-center gap-2">
		<h2 id="{uid}-title" class="text-sm font-medium">{news?.engine ?? m.engine_title()}</h2>
		<Switch
			aria-label={m.engine_title()}
			bind:checked={() => view.on, (on) => onview({ ...view, on })}
			class="me-auto"
		/>
		{#if view.on && news?.state.kind === 'timeUp'}
			<Button
				variant="ghost"
				size="icon-xs"
				aria-label={m.engine_think_on()}
				title={m.engine_think_on()}
				onclick={onretry}
			>
				<PlayIcon />
			</Button>
		{/if}
		<Button
			variant={threat ? 'secondary' : 'ghost'}
			size="icon-xs"
			aria-pressed={threat}
			aria-label={m.engine_threat()}
			title={m.engine_threat()}
			aria-keyshortcuts={shortcuts.aria('show-threat')}
			disabled={!view.on}
			onclick={() => onthreat(!threat)}
		>
			<SwordsIcon class={threat ? 'text-destructive' : undefined} />
		</Button>
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button variant="ghost" size="icon-xs" aria-label={m.engine_options()} {...props}>
						<EllipsisIcon />
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content class="w-auto" align="end">
				<DropdownMenu.RadioGroup
					aria-label={m.engine_lines()}
					bind:value={() => String(view.lines), (lines) => onview({ ...view, lines: Number(lines) })}
				>
					{#each LINES as count (count)}
						<DropdownMenu.RadioItem value={String(count)}>
							{m.engine_line_count({ count })}
						</DropdownMenu.RadioItem>
					{/each}
				</DropdownMenu.RadioGroup>
				<DropdownMenu.Separator />
				<DropdownMenu.CheckboxItem bind:checked={() => view.arrows, (arrows) => onview({ ...view, arrows })}>
					{m.engine_arrows()}
				</DropdownMenu.CheckboxItem>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	</div>

	{#if view.on && (error || failed)}
		<div role="alert" class="grid justify-items-start gap-2 text-sm">
			<p class="text-destructive">{error ?? failures[failed!.failure]}</p>
			{#if failed && failed.lastWords.length > 0}
				<details class="group w-full min-w-0">
					<summary
						class="flex min-h-7 cursor-pointer items-center gap-1 rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
					>
						{m.engine_last_words()}
						<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
					</summary>
					<pre
						dir="ltr"
						class="overflow-x-auto rounded-sm bg-muted p-2 font-mono text-xs">{failed.lastWords.join(
							'\n'
						)}</pre>
				</details>
			{/if}
			<Button variant="outline" onclick={onretry}>{m.engine_try_again()}</Button>
		</div>
	{:else}
		<p class="text-sm text-muted-foreground tabular-nums">{status}</p>
		{#if view.on && !nothingToFind && news?.state.kind !== 'gameOver'}
			<!-- As high as all lines from the start, so that nothing below jumps. Not read out: it changes all the time. -->
			<ol
				dir="ltr"
				aria-label={threat ? m.engine_best_threats() : m.engine_best_lines()}
				class="grid grid-cols-1 gap-1 text-sm tabular-nums"
			>
				{#each { length: view.lines }, i (i)}
					{@const line = lines[i]}
					<li class="flex h-7 items-center gap-2" aria-hidden={line ? undefined : true}>
						{#if line}
							<span
								data-slot="score"
								data-ahead={line.score.value >= 0 ? 'white' : 'black'}
								class="min-w-12 shrink-0 rounded-sm px-2 text-center font-bold"
							>
								{formatScore(line.score)}
							</span>
							<!-- The best line is bold, and its arrow on the board has a colour of its own. -->
							<span
								class={['truncate', i === 0 ? 'font-semibold' : 'text-muted-foreground']}
								title={line.sans.join(' ')}
							>
								{line.sans.join(' ')}
							</span>
						{/if}
					</li>
				{/each}
			</ol>
		{/if}
	{/if}
</section>

<style>
	/* Light where White is better and dark where Black is, like the evaluation bar. */
	[data-slot='score'][data-ahead='white'] {
		background: var(--score-white);
		color: var(--eval-black);
	}

	[data-slot='score'][data-ahead='black'] {
		background: var(--eval-black);
		color: var(--eval-white);
	}

	/* In high contrast a badge has the colour of the panel, so a line goes around it. */
	:global([data-contrast='more']) [data-slot='score'] {
		outline: 1px solid var(--input);
		outline-offset: -1px;
	}
</style>
