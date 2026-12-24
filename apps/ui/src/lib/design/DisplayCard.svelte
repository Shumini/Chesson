<!--
	@component
	Colour theme, text size and density on the Settings screen (FR-APP-09, FR-UI-09). They work at once.
-->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { appearance, TEXT_SIZES, type ColourTheme, type Density } from './appearance.svelte.ts';
	import SettingMenu from './SettingMenu.svelte';
	import SettingRows from './SettingRows.svelte';

	const finger = new MediaQuery('pointer: coarse');

	const system = $derived(m.display_system({ percent: appearance.system }));
	const textSizes = $derived([
		{ value: '', label: system },
		...TEXT_SIZES.map((percent) => ({ value: String(percent), label: m.display_percent({ percent }) }))
	]);
	const themes: { value: ColourTheme; label: string }[] = [
		{ value: 'system', label: m.display_theme_system() },
		{ value: 'light', label: m.display_theme_light() },
		{ value: 'dark', label: m.display_theme_dark() },
		{ value: 'contrast', label: m.display_theme_contrast() }
	];
	const densities: { value: Density; label: string }[] = [
		{ value: 'comfortable', label: m.display_comfortable() },
		{ value: 'compact', label: m.display_compact() }
	];
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.display_title()}</h2></Card.Title>
	</Card.Header>
	<Card.Content class="gap-4 compact:gap-3">
		<SettingRows>
			<SettingMenu
				name={m.display_theme()}
				help={m.display_theme_help()}
				options={themes}
				value={appearance.theme}
				onchange={(value) => (appearance.theme = value as ColourTheme)}
			/>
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
		</SettingRows>
	</Card.Content>
</Card.Root>
