<!-- The colours of the page follow the settings, as in the app's root layout. Elsewhere in Storybook the toolbar sets them. -->
<script lang="ts">
	import { ModeWatcher } from 'mode-watcher';
	import type { Snippet } from 'svelte';
	import { followContrastPreference } from '#lib/design/contrast.svelte.ts';

	let { children }: { children: Snippet } = $props();

	followContrastPreference();
</script>

<ModeWatcher disableHeadScriptInjection />
{@render children()}
