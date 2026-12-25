<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';

	const { Story } = defineMeta({
		title: 'Foundations/Tokens',
		parameters: { layout: 'padded', controls: { disable: true } }
	});

	type Swatch = { token: string; classes: string; sample?: boolean };

	// Class names are written out in full so that Tailwind generates them.
	const colourGroups: { title: string; swatches: Swatch[] }[] = [
		{
			title: 'Surfaces and text',
			swatches: [
				{ token: 'background / foreground', classes: 'bg-background text-foreground', sample: true },
				{ token: 'card / card-foreground', classes: 'bg-card text-card-foreground', sample: true },
				{
					token: 'popover / popover-foreground',
					classes: 'bg-popover text-popover-foreground',
					sample: true
				},
				{ token: 'muted / muted-foreground', classes: 'bg-muted text-muted-foreground', sample: true },
				{
					token: 'secondary / secondary-foreground',
					classes: 'bg-secondary text-secondary-foreground',
					sample: true
				},
				{
					token: 'primary / primary-foreground',
					classes: 'bg-primary text-primary-foreground',
					sample: true
				},
				{
					token: 'primary-hover / primary-foreground',
					classes: 'bg-primary-hover text-primary-foreground',
					sample: true
				},
				{
					token: 'primary-ink (green text) on card',
					classes: 'bg-card text-primary-ink',
					sample: true
				},
				{
					token: 'accent / accent-foreground',
					classes: 'bg-accent text-accent-foreground',
					sample: true
				},
				{
					token: 'destructive (on destructive/10)',
					classes: 'bg-destructive/10 text-destructive',
					sample: true
				}
			]
		},
		{
			title: 'Lines and focus',
			swatches: [
				{ token: 'border', classes: 'bg-border' },
				{ token: 'input', classes: 'bg-input' },
				{ token: 'ring', classes: 'bg-ring' },
				{ token: 'primary-lip', classes: 'bg-primary-lip' },
				{ token: 'overlay', classes: 'bg-overlay' }
			]
		},
		{
			title: 'Sidebar',
			swatches: [
				{
					token: 'sidebar / sidebar-foreground',
					classes: 'bg-sidebar text-sidebar-foreground',
					sample: true
				},
				{
					token: 'sidebar-primary / sidebar-primary-foreground',
					classes: 'bg-sidebar-primary text-sidebar-primary-foreground',
					sample: true
				},
				{
					token: 'sidebar-accent / sidebar-accent-foreground',
					classes: 'bg-sidebar-accent text-sidebar-accent-foreground',
					sample: true
				},
				{ token: 'sidebar-border', classes: 'bg-sidebar-border' },
				{ token: 'sidebar-ring', classes: 'bg-sidebar-ring' }
			]
		},
		{
			title: 'Charts',
			swatches: [
				{ token: 'chart-1', classes: 'bg-chart-1' },
				{ token: 'chart-2', classes: 'bg-chart-2' },
				{ token: 'chart-3', classes: 'bg-chart-3' },
				{ token: 'chart-4', classes: 'bg-chart-4' },
				{ token: 'chart-5', classes: 'bg-chart-5' }
			]
		},
		{
			title: 'Results of games',
			swatches: [
				{ token: 'outcome-won', classes: 'bg-outcome-won' },
				{ token: 'outcome-won-lip', classes: 'bg-outcome-won-lip' },
				{ token: 'outcome-won-ink', classes: 'bg-outcome-won-ink' },
				{ token: 'outcome-lost', classes: 'bg-outcome-lost' },
				{ token: 'outcome-lost-lip', classes: 'bg-outcome-lost-lip' },
				{ token: 'outcome-lost-ink', classes: 'bg-outcome-lost-ink' },
				{ token: 'outcome-drawn', classes: 'bg-outcome-drawn' },
				{ token: 'outcome-drawn-lip', classes: 'bg-outcome-drawn-lip' },
				{ token: 'outcome-drawn-ink', classes: 'bg-outcome-drawn-ink' }
			]
		},
		{
			title: 'Board',
			swatches: [
				{ token: 'board-light (Tournament)', classes: 'bg-board-light' },
				{ token: 'board-dark (Tournament)', classes: 'bg-board-dark' },
				{ token: 'board-highlight', classes: 'bg-board-highlight' },
				{ token: 'board-selected', classes: 'bg-board-selected' },
				{ token: 'board-check', classes: 'bg-board-check' },
				{ token: 'board-hint', classes: 'bg-board-hint' },
				{ token: 'board-focus', classes: 'bg-board-focus' },
				{ token: 'board-focus-ring', classes: 'bg-board-focus-ring' },
				{ token: 'eval-white', classes: 'bg-eval-white' },
				{ token: 'eval-black', classes: 'bg-eval-black' }
			]
		}
	];

	const moveLabels = [
		{ token: 'move-brilliant', label: 'Brilliant', classes: 'text-move-brilliant' },
		{ token: 'move-great', label: 'Great', classes: 'text-move-great' },
		{ token: 'move-best', label: 'Best', classes: 'text-move-best' },
		{ token: 'move-excellent', label: 'Excellent', classes: 'text-move-excellent' },
		{ token: 'move-good', label: 'Good', classes: 'text-move-good' },
		{ token: 'move-book', label: 'Book', classes: 'text-move-book' },
		{ token: 'move-inaccuracy', label: 'Inaccuracy', classes: 'text-move-inaccuracy' },
		{ token: 'move-mistake', label: 'Mistake', classes: 'text-move-mistake' },
		{ token: 'move-miss', label: 'Miss', classes: 'text-move-miss' },
		{ token: 'move-blunder', label: 'Blunder', classes: 'text-move-blunder' }
	];

	const typeScale = [
		{ name: 'text-xs', size: '12 / 16 px', classes: 'text-xs' },
		{ name: 'text-sm', size: '14 / 20 px', classes: 'text-sm' },
		{ name: 'text-base', size: '16 / 24 px', classes: 'text-base' },
		{ name: 'text-xl', size: '20 / 28 px', classes: 'text-xl' },
		{ name: 'text-2xl', size: '24 / 32 px', classes: 'text-2xl' },
		{ name: 'text-3xl', size: '32 / 40 px', classes: 'text-3xl' }
	];

	const weights = [
		{ name: 'font-normal', value: '400', classes: 'font-normal' },
		{ name: 'font-medium', value: '500', classes: 'font-medium' },
		{ name: 'font-semibold', value: '600', classes: 'font-semibold' },
		{ name: 'font-bold', value: '700, headings, buttons and large numbers', classes: 'font-bold' }
	];

	const spacing = [
		{ step: '1', px: '4 px', classes: 'w-1' },
		{ step: '2', px: '8 px', classes: 'w-2' },
		{ step: '3', px: '12 px', classes: 'w-3' },
		{ step: '4', px: '16 px', classes: 'w-4' },
		{ step: '6', px: '24 px', classes: 'w-6' },
		{ step: '8', px: '32 px', classes: 'w-8' },
		{ step: '12', px: '48 px', classes: 'w-12' },
		{ step: '16', px: '64 px', classes: 'w-16' }
	];

	const radii = [
		{ name: 'rounded-sm', px: '6 px: chips, inputs', classes: 'rounded-sm' },
		{ name: 'rounded-md', px: '10 px: buttons, tabs, menus, the board', classes: 'rounded-md' },
		{ name: 'rounded-lg', px: '16 px: cards, dialogs', classes: 'rounded-lg' },
		{ name: 'rounded-full', px: 'pill: badges, toggles', classes: 'rounded-full' }
	];

	const shadows = [
		{ name: 'shadow-1', use: 'Buttons, cards of games', classes: 'shadow-1' },
		{ name: 'shadow-2', use: 'Panels and the board', classes: 'shadow-2' },
		{ name: 'shadow-3', use: 'Popovers and menus', classes: 'shadow-3' },
		{ name: 'shadow-4', use: 'Dialogs', classes: 'shadow-4' }
	];

	const durations = [
		{ name: 'duration-80', use: 'Button press', classes: 'duration-80' },
		{ name: 'duration-120', use: 'Hover, focus, small state changes', classes: 'duration-120' },
		{ name: 'duration-150', use: 'Piece moves', classes: 'duration-150' },
		{ name: 'duration-200', use: 'Menus, tooltips, dialogs', classes: 'duration-200' },
		{ name: 'duration-300', use: 'Sheets and large surfaces', classes: 'duration-300' }
	];
</script>

<Story name="Colour" asChild>
	<div class="grid gap-8">
		<h2 class="text-xl font-semibold">Colour</h2>
		{#each colourGroups as group (group.title)}
			<section class="grid gap-3">
				<h3 class="text-sm font-semibold">{group.title}</h3>
				<div class="grid grid-cols-4 gap-4">
					{#each group.swatches as swatch (swatch.token)}
						<figure class="grid gap-2">
							<div
								class="flex h-16 items-center justify-center rounded-md ring-1 ring-border {swatch.classes}"
							>
								{#if swatch.sample}<span class="text-sm font-medium">Aa 1.e4</span>{/if}
							</div>
							<figcaption class="text-xs text-muted-foreground">{swatch.token}</figcaption>
						</figure>
					{/each}
				</div>
			</section>
		{/each}
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Move labels (text on background, card and popover)</h3>
			<div class="grid grid-cols-3 gap-4">
				{#each ['bg-background', 'bg-card', 'bg-popover'] as surface (surface)}
					<ul class="grid gap-1 rounded-md p-3 ring-1 ring-border {surface}">
						{#each moveLabels as move (move.token)}
							<li class="flex justify-between text-sm">
								<span class="font-semibold {move.classes}">{move.label}</span>
								<span class="text-xs text-muted-foreground">{move.token}</span>
							</li>
						{/each}
					</ul>
				{/each}
			</div>
		</section>
	</div>
</Story>

<Story name="Typography" asChild>
	<div class="grid gap-8">
		<h2 class="text-xl font-semibold">Typography</h2>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Type scale (Google Sans Flex)</h3>
			<table class="text-start">
				<thead class="text-xs text-muted-foreground">
					<tr>
						<th scope="col" class="pe-6 pb-2 font-medium">Class</th>
						<th scope="col" class="pe-6 pb-2 font-medium">Size / line height</th>
						<th scope="col" class="pb-2 font-medium">Sample</th>
					</tr>
				</thead>
				<tbody>
					{#each typeScale as step (step.name)}
						<tr>
							<td class="pe-6 text-xs text-muted-foreground">{step.name}</td>
							<td class="pe-6 text-xs text-muted-foreground tabular-nums">{step.size}</td>
							<td class={step.classes}>Sicilian Defence, Najdorf Variation</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</section>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Weights</h3>
			{#each weights as weight (weight.name)}
				<p class="text-base {weight.classes}">
					{weight.value}
					{weight.name}: Knight to f3, check.
				</p>
			{/each}
		</section>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Tabular numbers for evaluations and clocks</h3>
			<div class="grid grid-cols-2 gap-4 text-xl">
				<div class="grid gap-1">
					<span class="text-xs text-muted-foreground">tabular-nums</span>
					<span class="tabular-nums">+0.35</span>
					<span class="tabular-nums">−11.80</span>
					<span class="tabular-nums">04:59.1</span>
				</div>
				<div class="grid gap-1">
					<span class="text-xs text-muted-foreground">proportional (do not use for numbers)</span>
					<span>+0.35</span>
					<span>−11.80</span>
					<span>04:59.1</span>
				</div>
			</div>
		</section>
	</div>
</Story>

<Story name="Spacing" asChild>
	<div class="grid gap-4">
		<h2 class="text-xl font-semibold">Spacing (4 px base)</h2>
		<p class="text-sm text-muted-foreground">
			Padding, margin, gap, inset and size utilities accept only these steps.
		</p>
		<table class="text-start">
			<thead class="text-xs text-muted-foreground">
				<tr>
					<th scope="col" class="pe-6 pb-2 font-medium">Step</th>
					<th scope="col" class="pe-6 pb-2 font-medium">Size</th>
					<th scope="col" class="pb-2 font-medium">Scale</th>
				</tr>
			</thead>
			<tbody>
				{#each spacing as step (step.step)}
					<tr>
						<td class="pe-6 text-sm font-medium tabular-nums">{step.step}</td>
						<td class="pe-6 text-xs text-muted-foreground tabular-nums">{step.px}</td>
						<td class="py-1"><div class="h-4 rounded-sm bg-primary {step.classes}"></div></td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</Story>

<Story name="Shape, elevation and motion" asChild>
	<div class="grid gap-8">
		<h2 class="text-xl font-semibold">Shape, elevation and motion</h2>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Radius</h3>
			<div class="flex gap-6">
				{#each radii as radius (radius.name)}
					<figure class="grid justify-items-center gap-2">
						<div class="size-16 bg-muted ring-1 ring-border {radius.classes}"></div>
						<figcaption class="text-xs text-muted-foreground">{radius.name} ({radius.px})</figcaption>
					</figure>
				{/each}
			</div>
		</section>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Elevation</h3>
			<div class="flex gap-8">
				{#each shadows as shadow (shadow.name)}
					<div class="grid gap-1 rounded-lg bg-card p-4 {shadow.classes}">
						<span class="text-sm font-medium">{shadow.name}</span>
						<span class="text-xs text-muted-foreground">{shadow.use}</span>
					</div>
				{/each}
			</div>
		</section>
		<section class="grid gap-3">
			<h3 class="text-sm font-semibold">Motion (ease-out; hover a row)</h3>
			<p class="text-xs text-muted-foreground">
				With reduced motion requested, transitions and animations finish immediately.
			</p>
			<table class="text-start">
				<thead class="text-xs text-muted-foreground">
					<tr>
						<th scope="col" class="pe-6 pb-2 font-medium">Class</th>
						<th scope="col" class="pe-6 pb-2 font-medium">Use</th>
						<th scope="col" class="pb-2 font-medium">Demo</th>
					</tr>
				</thead>
				<tbody>
					{#each durations as duration (duration.name)}
						<tr class="group">
							<td class="pe-6 text-sm font-medium">{duration.name}</td>
							<td class="pe-6 text-xs text-muted-foreground">{duration.use}</td>
							<td class="w-16 py-1">
								<div
									class="size-4 rounded-full bg-primary transition-transform ease-out group-hover:translate-x-12 {duration.classes}"
								></div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</section>
	</div>
</Story>
