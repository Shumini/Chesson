<!--
	@component
	The keyboard shortcuts on the Settings screen (FR-APP-05), which open in a window of their own.
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ShortcutsEditor from './ShortcutsEditor.svelte';

	let open = $state(false);
</script>

<Card.Root>
	<Card.Header>
		<Card.Title><h2>{m.action_show_shortcuts()}</h2></Card.Title>
		<Card.Description>{m.shortcuts_about()}</Card.Description>
	</Card.Header>
	<Card.Content>
		<Button variant="outline" class="self-start" onclick={() => (open = true)}>{m.shortcuts_change()}</Button>
	</Card.Content>
</Card.Root>

<ShortcutsEditor bind:open />
