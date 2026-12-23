<!-- Story fixture: a screen that offers every action and reports what ran. -->
<script lang="ts">
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { actionIds, type ActionId } from '#lib/actions/catalogue.ts';
	import { offerActions, type Handlers } from '#lib/actions/registry.svelte.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { sections } from '#lib/settings/sections.ts';
	import { destinations } from '#lib/shell/navigation.ts';

	interface Props {
		run: (id: ActionId) => void;
		disabled?: ActionId[];
	}

	let { run, disabled = [] }: Props = $props();

	const others = ['show-commands', 'show-shortcuts'];
	const own = actionIds.filter((id) => !/^(go|settings)-/.test(id) && !others.includes(id));
	const handlers: Handlers = Object.fromEntries(
		own.map((id) => [id, { run: () => run(id), disabled: () => disabled.includes(id) }])
	);
	offerActions(handlers);

	const places = new Map<string, ActionId>([
		...destinations.map(({ id, href }) => [href, `go-${id}`] as const),
		...sections.map(({ id, href }) => [href, `settings-${id}`] as const)
	]);
</script>

<ActionCenter navigate={(href) => run(places.get(href)!)} />
<div class="grid max-w-xs gap-4">
	<div data-slot="chessboard"><button type="button" class="size-12">Square</button></div>
	<Input aria-label="Text" />
</div>
