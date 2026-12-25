<!--
	@component
	The themes to choose from, and how the player does at each (FR-TAC-03). A change counts from the next puzzle on.
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { grouped, percentSolved, themeName, type ThemeResults } from './themes.ts';

	interface Props {
		/** Every theme of the pack, and those that the player met in another one. */
		themes: readonly ThemeResults[];
		chosen: readonly string[];
		onchoose: (themes: string[]) => void;
	}

	let { themes, chosen, onchoose }: Props = $props();

	const uid = $props.id();

	const toggle = (theme: string) =>
		onchoose(chosen.includes(theme) ? chosen.filter((other) => other !== theme) : [...chosen, theme]);
</script>

<div class="grid gap-4">
	<div class="grid justify-items-start gap-2">
		<p class="text-sm text-muted-foreground">{m.training_themes_help()}</p>
		<Button
			variant="outline"
			size="xs"
			aria-pressed={chosen.length === 0}
			disabled={chosen.length === 0}
			onclick={() => onchoose([])}
		>
			{m.training_all_themes()}
		</Button>
	</div>
	{#each grouped(themes) as group, i (group.name)}
		<section aria-labelledby="{uid}-{i}" class="grid gap-1">
			<h2 id="{uid}-{i}" class="text-sm font-bold">{group.name}</h2>
			<ul class="grid gap-1">
				{#each group.themes as results (results.theme)}
					{@const id = `${uid}-${results.theme}`}
					<li class="flex min-h-7 items-center gap-2 text-sm pointer-coarse:min-h-12">
						<Checkbox
							{id}
							aria-describedby="{id}-results"
							disabled={!results.isInPack}
							checked={chosen.includes(results.theme)}
							onCheckedChange={() => toggle(results.theme)}
						/>
						<!-- With large text, the results go below the name. -->
						<div class="flex min-w-0 flex-1 flex-wrap justify-between gap-x-2">
							<label for={id} class="min-w-fit flex-1">{themeName(results.theme)}</label>
							<span id="{id}-results" class="text-end text-muted-foreground tabular-nums">
								{#if results.attempts > 0}
									<span class="sr-only">
										{m.training_theme_results_spoken({ solved: results.solved, attempts: results.attempts })}
									</span>
									<span aria-hidden="true">
										{m.training_theme_results({
											solved: results.solved,
											attempts: results.attempts,
											percent: percentSolved(results)
										})}
									</span>
								{:else}
									<span class="sr-only">{m.training_theme_new()}</span>
								{/if}
							</span>
						</div>
					</li>
				{/each}
			</ul>
		</section>
	{/each}
</div>
