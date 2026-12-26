<!--
	@component
	A player's name at a site, which is checked while it is typed. A name that nobody has never holds the player up (UF-01).
-->
<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { formatSource } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { NameCheck } from './name-check.svelte.ts';

	interface Props {
		check: NameCheck;
	}

	let { check }: Props = $props();

	const id = $props.id();
	const { answer } = $derived(check);
</script>

<div class="grid gap-2">
	<label for="{id}-name" class="font-semibold">
		{m.first_start_name_at({ site: formatSource(check.site) })}
	</label>
	<Input
		id="{id}-name"
		autocapitalize="off"
		autocomplete="off"
		autocorrect="off"
		spellcheck={false}
		aria-invalid={answer?.kind === 'missing'}
		aria-describedby="{id}-answer"
		bind:value={() => check.text, check.type}
	/>
	<!-- It keeps its line, so that nothing moves while the player types. -->
	<p id="{id}-answer" role="status" class="min-h-5 text-sm wrap-anywhere">
		{#if check.asked !== null}
			<span class="text-muted-foreground">{m.first_start_checking({ name: check.asked })}</span>
		{:else if answer?.kind === 'found'}
			<span class="flex items-center gap-1 text-primary-ink">
				<CircleCheckIcon class="size-4 shrink-0" aria-hidden="true" />
				{m.first_start_found({ name: answer.name })}
			</span>
		{:else if answer?.kind === 'missing'}
			<span class="text-destructive">{answer.reason}</span>
		{:else if answer}
			<span class="text-muted-foreground">
				{m.first_start_unreachable({ app: APP_NAME, reason: answer.reason })}
			</span>
		{/if}
	</p>
</div>
