<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { Badge, type BadgeVariant } from '#lib/components/ui/badge/index.ts';
	import * as Kbd from '#lib/components/ui/kbd/index.ts';

	const variants: BadgeVariant[] = ['default', 'secondary', 'outline', 'ghost', 'destructive', 'link'];

	const { Story } = defineMeta({
		title: 'Components/Badge and Kbd',
		component: Badge,
		argTypes: { variant: { control: 'select', options: variants } },
		args: { variant: 'default' }
	});
</script>

<Story name="Badge">Blitz</Story>

<Story name="Badge as link" args={{ href: '#openings', variant: 'outline' }}>Najdorf</Story>
<Story name="Short badge as link" args={{ href: '#move', variant: 'outline' }}>1</Story>

<Story name="All badges" parameters={{ controls: { disable: true } }} asChild>
	<div class="flex flex-wrap gap-2">
		{#each variants as variant (variant)}
			<Badge {variant}>{variant}</Badge>
		{/each}
	</div>
</Story>

<Story name="Keyboard shortcuts" parameters={{ controls: { disable: true } }} asChild>
	<p class="flex items-center gap-2 text-sm">
		Flip the board with <Kbd.Root>F</Kbd.Root>, open the palette with
		<Kbd.Group><Kbd.Root>Ctrl</Kbd.Root><Kbd.Root>K</Kbd.Root></Kbd.Group>
	</p>
</Story>
