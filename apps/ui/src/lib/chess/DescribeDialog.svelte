<!--
	@component
	The position on the board in words (FR-ACC-04): for each side its pieces, or its ranks.
-->
<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeByPiece, describeByRank, describeTurn } from './describe.ts';

	interface Props {
		open: boolean;
		fen: string;
	}

	let { open = $bindable(), fen }: Props = $props();

	const WAYS = [
		{ value: 'piece', name: m.describe_by_piece(), describe: describeByPiece },
		{ value: 'rank', name: m.describe_by_rank(), describe: describeByRank }
	];
</script>

<Dialog.Root bind:open>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.describe_title()}</Dialog.Title>
			<Dialog.Description>{describeTurn(fen)}</Dialog.Description>
		</Dialog.Header>
		<Tabs.Root value="piece">
			<Tabs.List>
				{#each WAYS as { value, name } (value)}
					<Tabs.Trigger {value}>{name}</Tabs.Trigger>
				{/each}
			</Tabs.List>
			{#each WAYS as { value, describe } (value)}
				<Tabs.Content {value} class="grid content-start gap-2 text-base">
					{#each describe(fen) as sentence (sentence)}
						<p>{sentence}</p>
					{/each}
				</Tabs.Content>
			{/each}
		</Tabs.Root>
	</Dialog.Content>
</Dialog.Root>
