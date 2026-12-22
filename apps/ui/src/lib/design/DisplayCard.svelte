<!--
	@component
	Text size and density on the Settings screen (FR-APP-09). Both work at once.
-->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { appearance, TEXT_SIZES, type Density } from './appearance.svelte.ts';
	import SettingMenu from './SettingMenu.svelte';

	const finger = new MediaQuery('pointer: coarse');

	const system = $derived(m.display_system({ percent: appearance.system }));
	const textSizes = $derived([
		{ value: '', label: system },
		...TEXT_SIZES.map((percent) => ({ value: String(percent), label: m.display_percent({ percent }) }))
	]);
	const densities: { value: Density; label: string }[] = [
		{ value: 'comfortable', label: m.display_comfortable() },
		{ value: 'compact', label: m.display_compact() }
	];
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{m.display_title()}</Card.Title>
	</Card.Header>
	<Card.Content class="gap-4 compact:gap-3">
		<SettingMenu
			name={m.display_text_size()}
			help={m.display_text_size_help()}
			options={textSizes}
			value={appearance.textSize === null ? '' : String(appearance.textSize)}
			onchange={(value) => (appearance.textSize = value === '' ? null : Number(value))}
		/>
		{#if !finger.current}
			<SettingMenu
				name={m.display_density()}
				help={m.display_density_help()}
				options={densities}
				value={appearance.density}
				onchange={(value) => (appearance.density = value as Density)}
			/>
		{/if}
	</Card.Content>
</Card.Root>
