<!--
	@component
	The messages of the app, off the controls of the open screen.
-->
<script lang="ts">
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { messagePlace } from './messages.svelte.ts';

	interface Props {
		/** How long a message stays, in ms. */
		duration?: number;
	}

	let { duration }: Props = $props();

	const offset = $derived(messagePlace.above === null ? undefined : { bottom: messagePlace.above });
</script>

<Toaster {duration} {offset} mobileOffset={offset} visibleToasts={messagePlace.most} />
