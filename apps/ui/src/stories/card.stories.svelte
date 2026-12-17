<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';

	const { Story } = defineMeta({
		title: 'Components/Card',
		component: Card.Root,
		argTypes: { size: { control: 'inline-radio', options: ['default', 'sm'] } },
		args: { size: 'default' }
	});
</script>

{#snippet template(args: ComponentProps<typeof Card.Root>)}
	<Card.Root {...args} class="w-2xs">
		<Card.Header>
			<Card.Title>Sicilian Defence, Najdorf</Card.Title>
			<Card.Description>Played 12 times this month</Card.Description>
		</Card.Header>
		<Card.Content>
			<p>Accuracy <span class="font-semibold tabular-nums">87.4</span></p>
		</Card.Content>
		<Card.Footer class="gap-2">
			<Button size="sm">Review</Button>
			<Button size="sm" variant="ghost">Skip</Button>
		</Card.Footer>
	</Card.Root>
{/snippet}

<Story name="Default" {template} />

<Story name="Small" args={{ size: 'sm' }} {template} />

<Story name="With action">
	{#snippet template(args)}
		<Card.Root {...args} class="w-xs">
			<Card.Header>
				<Card.Title>Daily puzzle</Card.Title>
				<Card.Description>White to move and win material</Card.Description>
				<Card.Action>
					<Button size="sm" variant="outline">Solve</Button>
				</Card.Action>
			</Card.Header>
			<Card.Content>
				<p class="text-muted-foreground">Rated 1450. Solved by 61% of players.</p>
			</Card.Content>
		</Card.Root>
	{/snippet}
</Story>

<Story name="Header only">
	{#snippet template(args)}
		<Card.Root {...args} class="w-2xs">
			<Card.Header>
				<Card.Title>No games yet</Card.Title>
				<Card.Description>Import a PGN file to start reviewing.</Card.Description>
			</Card.Header>
		</Card.Root>
	{/snippet}
</Story>
