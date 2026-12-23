<!--
	@component
	Imports, from every screen: the window, the drop target, and a message when an import ends in the background.
	Sits once in the root layout.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { accounts } from '#lib/accounts/accounts.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { gameList } from './games.svelte.ts';
	import { imports } from './import.svelte.ts';
	import ImportDialog from './ImportDialog.svelte';
	import { summary } from './report.ts';

	onMount(() => {
		void imports.watch(({ report }) => {
			const failed = report.end.kind === 'failed';
			const show = failed ? toast.error : toast.success;
			show(m.common_sentence({ text: summary(report) }), {
				// A failure stays until the player has seen it.
				...(failed && { duration: Infinity }),
				action: { label: m.common_details(), onClick: () => (imports.open = true) }
			});
		});
	});

	// New games show up at the end of an import, and the first ones at once.
	const added = $derived.by(() => {
		if (imports.state.kind === 'done') return 'all';
		const started = imports.state.kind === 'importing' && imports.state.totals.stored > 0;
		return started && gameList.mayBeEmpty ? 'some' : 'none';
	});
	$effect(() => {
		if (added !== 'none') untrack(() => gameList.reload());
	});
</script>

{#if imports.dragging}
	<div
		class="pointer-events-none fixed inset-4 z-50 grid place-items-center rounded-lg border-2 border-dashed border-primary bg-background/90"
	>
		<p class="text-xl font-semibold">{m.import_drop()}</p>
	</div>
{/if}

<ImportDialog
	state={imports.state}
	open={imports.open}
	mine={imports.mine}
	error={imports.error}
	onaccount={() => {
		imports.close();
		accounts.window = { kind: 'add' };
	}}
	onchoose={imports.choose}
	onpaste={imports.paste}
	onmark={imports.mark}
	onstart={imports.start}
	oncancel={imports.cancel}
	onclose={imports.close}
	ongames={() => {
		imports.close();
		gameList.showNewest();
		void goto('/review');
	}}
/>
