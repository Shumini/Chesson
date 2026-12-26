<!--
	@component
	What the player sees instead of the app while their library is copied to where it belongs (FR-DAT-09).
-->
<script lang="ts">
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import { APP_NAME } from '#lib/app-name.ts';
	import { m } from '#lib/paraglide/messages.js';

	const titleId = $props.id();
</script>

<!-- With large text it scrolls, and it has no control that the keyboard could reach. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<main
	data-slot="preparing"
	tabindex="0"
	aria-labelledby={titleId}
	class="flex size-full flex-col items-center justify-center-safe overflow-y-auto bg-background p-4 text-foreground outline-none ring-inset focus-visible:ring-3 focus-visible:ring-ring sm:p-6"
>
	<div role="status" class="grid max-w-xl justify-items-center gap-2 text-center">
		<Loader2Icon class="mb-2 size-8 animate-spin text-primary" aria-hidden="true" />
		<h1 id={titleId} class="text-2xl font-bold text-balance">{m.preparing_title()}</h1>
		<p class="text-muted-foreground">{m.preparing_about({ app: APP_NAME })}</p>
	</div>
</main>
