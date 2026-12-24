<!--
	@component
	Sounds on the Settings screen (FR-UI-08, FR-APP-09): all of them, how loud, and each one. A change is heard at once.
-->
<script lang="ts">
	import * as Card from '#lib/components/ui/card/index.ts';
	import SettingRows from '#lib/design/SettingRows.svelte';
	import SettingSwitch from '#lib/design/SettingSwitch.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { SoundName } from './player.ts';
	import { SOUNDS, sounds } from './sounds.svelte.ts';

	const uid = $props.id();
	const settings = $derived(sounds.current);

	const TEXTS: Record<SoundName, { name: string; help: string }> = {
		move: { name: m.sounds_move(), help: m.sounds_move_help() },
		capture: { name: m.sounds_capture(), help: m.sounds_capture_help() },
		check: { name: m.sounds_check(), help: m.sounds_check_help() }
	};
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.sounds_title()}</h2></Card.Title>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<SettingRows>
			<SettingSwitch
				name={m.sounds_on()}
				help={m.sounds_on_help()}
				checked={settings.on}
				onchange={(on) => {
					sounds.change({ on });
					if (on) sounds.try('move');
				}}
			/>
			<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
				<label for="{uid}-volume" class="min-w-min flex-1 basis-1/3 font-medium">{m.sounds_volume()}</label>
				<!-- The whole height reacts, not only the thin line. -->
				<input
					id="{uid}-volume"
					type="range"
					min="0"
					max="100"
					step="5"
					class="h-7 min-w-0 flex-1 basis-1/3 cursor-pointer rounded-sm accent-primary outline-none focus-visible:ring-3 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:h-12"
					disabled={!settings.on}
					aria-valuetext={m.sounds_percent({ percent: settings.volume })}
					value={settings.volume}
					oninput={({ currentTarget }) => sounds.change({ volume: currentTarget.valueAsNumber })}
					onchange={() => sounds.try('move')}
				/>
				<output for="{uid}-volume" class="w-12 text-end tabular-nums" aria-hidden="true">
					{m.sounds_percent({ percent: settings.volume })}
				</output>
			</div>
			{#each SOUNDS as sound (sound)}
				<SettingSwitch
					{...TEXTS[sound]}
					checked={settings[sound]}
					disabled={!settings.on}
					onchange={(isOn) => {
						sounds.change({ [sound]: isOn });
						if (isOn) sounds.try(sound);
					}}
				/>
			{/each}
		</SettingRows>
	</Card.Content>
</Card.Root>
