<!--
	@component
	Boards and pieces on the Settings screen (FR-APP-09, FR-UI-01, FR-UI-05). Every board in the app changes at once, and
	so do the previews: each shows its own choice together with the others that were made.
-->
<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { highContrast } from '#lib/design/contrast.svelte.ts';
	import SettingMenu from '#lib/design/SettingMenu.svelte';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import BoardPreview from './BoardPreview.svelte';
	import { boardLook, type BoardLook, type MoveMethod, type PieceSpeed } from './look.svelte.ts';
	import {
		BOARD_THEME_NAMES,
		BOARD_THEMES,
		PALETTE_NAMES,
		PIECE_PALETTES,
		PIECE_SET_NAMES,
		PIECE_SETS
	} from './theme.ts';

	const uid = $props.id();
	const look = $derived(boardLook.current);

	const methods: { value: MoveMethod; label: string }[] = [
		{ value: 'both', label: m.board_settings_method_both() },
		{ value: 'drag', label: m.board_settings_method_drag() },
		{ value: 'click', label: m.board_settings_method_click() }
	];
	const speeds: { value: PieceSpeed; label: string }[] = [
		{ value: 'off', label: m.board_settings_speed_off() },
		{ value: 'fast', label: m.board_settings_speed_fast() },
		{ value: 'normal', label: m.board_settings_speed_normal() },
		{ value: 'slow', label: m.board_settings_speed_slow() }
	];
</script>

<!-- Its value is one of the settings, which the choice changes. -->
{#snippet choice(group: string, change: Partial<BoardLook>, name: string)}
	{@const shown = { ...look, ...change }}
	{@const isChosen = Object.entries(change).every(([key, value]) => look[key as keyof BoardLook] === value)}
	<label
		class="relative grid cursor-pointer grid-cols-1 content-start gap-2 rounded-md bg-tile p-2 pb-3 shadow-lip-secondary transition-all duration-80 hover:bg-face-hover active:press-sink active:shadow-lip-secondary-pressed has-checked:shadow-lip-chosen has-focus-visible:ring-3 has-focus-visible:ring-ring"
	>
		<input
			type="radio"
			name="{uid}-{group}"
			class="sr-only"
			checked={isChosen}
			onchange={() => boardLook.change(change)}
		/>
		<BoardPreview theme={shown.theme} pieceSet={shown.pieceSet} palette={shown.palette} />
		{name}
		<!-- Not by colour alone (FR-ACC-05). On the corner, so that no name has to make room for it. -->
		{#if isChosen}
			<CheckIcon class="absolute -end-2 -top-2 size-5 rounded-full bg-primary p-1 text-primary-foreground" />
		{/if}
	</label>
{/snippet}

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.board_settings_title()}</h2></Card.Title>
	</Card.Header>
	<Card.Content class="@container gap-6 compact:gap-4">
		<fieldset class="min-w-0">
			<legend class="mb-2 text-base font-bold">{m.board_settings_theme()}</legend>
			{#if highContrast.current}
				<p class="mb-2 text-muted-foreground">{m.board_settings_theme_contrast()}</p>
			{/if}
			<div class="grid grid-cols-pair gap-2">
				{#each BOARD_THEMES as theme (theme)}
					{@render choice('theme', { theme }, BOARD_THEME_NAMES[theme])}
				{/each}
			</div>
		</fieldset>
		<div class="grid gap-x-8 gap-y-6 @3xl:grid-cols-2 compact:gap-y-4">
			<fieldset class="min-w-0">
				<legend class="mb-2 text-base font-bold">{m.board_settings_pieces()}</legend>
				<div class="grid grid-cols-pair gap-2">
					{#each PIECE_SETS as pieceSet (pieceSet)}
						{@render choice('pieces', { pieceSet }, PIECE_SET_NAMES[pieceSet])}
					{/each}
				</div>
			</fieldset>
			<!-- cburnett has one look. -->
			{#if look.pieceSet === 'chesson-regular'}
				<fieldset class="min-w-0">
					<legend class="mb-2 text-base font-bold">{m.board_settings_palette()}</legend>
					<div class="grid grid-cols-pair gap-2">
						{#each PIECE_PALETTES as palette (palette)}
							{@render choice('palette', { palette }, PALETTE_NAMES[palette])}
						{/each}
					</div>
				</fieldset>
			{/if}
		</div>
		<SettingRows>
			<SettingSwitch
				name={m.board_settings_coordinates()}
				help={m.board_settings_coordinates_help()}
				checked={look.coordinates}
				onchange={(coordinates) => boardLook.change({ coordinates })}
			/>
			<SettingMenu
				name={m.board_settings_method()}
				help={m.board_settings_method_help()}
				options={methods}
				value={look.moveMethod}
				onchange={(value) => boardLook.change({ moveMethod: value as MoveMethod })}
			/>
			<SettingMenu
				name={m.board_settings_speed()}
				help={m.board_settings_speed_help()}
				options={speeds}
				value={look.speed}
				onchange={(value) => boardLook.change({ speed: value as PieceSpeed })}
			/>
		</SettingRows>
	</Card.Content>
</Card.Root>
