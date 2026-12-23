<script lang="ts">
	import { analyze } from '#lib/analyze/analyze.svelte.ts';
	import AnalyzeScreen from '#lib/analyze/AnalyzeScreen.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<title>{m.common_page_title({ page: m.screen_analyze() })}</title>
</svelte:head>

<AnalyzeScreen {analyze} />
