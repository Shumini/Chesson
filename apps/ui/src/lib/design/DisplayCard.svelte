<!--
	@component
	Text size and density on the Settings screen (FR-APP-09). Both work at once.
-->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { appearance, TEXT_SIZES, type Density } from './appearance.svelte.ts';
	import SettingMenu from './SettingMenu.svelte';

	const finger = new MediaQuery('pointer: coarse');

	const system = $derived(`System (${appearance.system}%)`);
	const textSizes = $derived([
		{ value: '', label: system },
		...TEXT_SIZES.map((percent) => ({ value: String(percent), label: `${percent}%` }))
	]);
	const densities: { value: Density; label: string }[] = [
		{ value: 'comfortable', label: 'Comfortable' },
		{ value: 'compact', label: 'Compact' }
	];
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>Display</Card.Title>
	</Card.Header>
	<Card.Content class="gap-4 compact:gap-3">
		<SettingMenu
			name="Text size"
			help="Buttons and lists grow with the text."
			options={textSizes}
			value={appearance.textSize === null ? '' : String(appearance.textSize)}
			onchange={(value) => (appearance.textSize = value === '' ? null : Number(value))}
		/>
		{#if !finger.current}
			<SettingMenu
				name="Density"
				help="Compact shows more games at once."
				options={densities}
				value={appearance.density}
				onchange={(value) => (appearance.density = value as Density)}
			/>
		{/if}
	</Card.Content>
</Card.Root>
