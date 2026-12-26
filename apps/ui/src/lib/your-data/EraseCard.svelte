<!--
	@component
	The way to delete all data, at the end of the Settings about it (FR-DAT-06).
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** Opens the window that asks first. */
		onask: () => void;
	}

	let { onask }: Props = $props();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.erase_title()}</h2></Card.Title>
		<Card.Description>{m.erase_about({ app: APP_NAME })}</Card.Description>
	</Card.Header>
	<Card.Content>
		<Button variant="destructive" class="self-start" onclick={onask}>{m.erase_ask()}</Button>
	</Card.Content>
</Card.Root>
