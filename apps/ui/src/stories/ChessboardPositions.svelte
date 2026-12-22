<!--
	Story harness: a board whose position the play function can change from outside, the way the
	analysis page does on undo. N (or the button) shows the next position in `positions`.
-->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import type { LegalMove } from '#lib/board/moves.ts';
	import { Button } from '#lib/components/ui/button/index.ts';

	type Props = Omit<ComponentProps<typeof Chessboard>, 'fen' | 'dests'> & {
		positions: { fen: string; dests: LegalMove[] }[];
	};

	let { positions, ...board }: Props = $props();
	let index = $state(0);
	const position = $derived(positions[index % positions.length]!);

	function next() {
		index += 1;
	}

	// Like the page's shortcuts, this listens on the window, so it also works while the promotion chooser is open.
	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'n') next();
	}
</script>

<svelte:window onkeydown={onKeydown} />

<div class="flex w-md flex-col items-start gap-2">
	<Chessboard {...board} fen={position.fen} dests={position.dests} />
	<Button variant="outline" size="sm" onclick={next}>Next position</Button>
</div>
