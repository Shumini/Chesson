<script module lang="ts">
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import FlipVerticalIcon from '@lucide/svelte/icons/flip-vertical-2';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, fn, userEvent, within } from 'storybook/test';
	import { Button, type ButtonProps } from '#lib/components/ui/button/index.ts';

	const variants = ['default', 'secondary', 'outline', 'ghost', 'destructive', 'link'] as const;
	const textSizes = ['xs', 'sm', 'default', 'lg'] as const;
	const iconSizes = ['icon-xs', 'icon-sm', 'icon', 'icon-lg'] as const;

	const { Story } = defineMeta({
		title: 'Components/Button',
		component: Button,
		argTypes: {
			variant: { control: 'select', options: variants },
			size: { control: 'select', options: [...textSizes, ...iconSizes] },
			disabled: { control: 'boolean' },
			loading: { control: 'boolean' }
		},
		args: { variant: 'default', size: 'default', disabled: false, loading: false, onclick: fn() }
	});
</script>

{#snippet template(args: ButtonProps)}
	<Button {...args}>Analyse game</Button>
{/snippet}

<Story
	name="Default"
	{template}
	play={async ({ args, canvasElement }) => {
		const button = within(canvasElement).getByRole('button', { name: 'Analyse game' });
		await userEvent.click(button);
		await expect(args.onclick).toHaveBeenCalledOnce();
		await userEvent.tab();
		await userEvent.tab({ shift: true });
		await expect(button).toHaveFocus();
	}}
/>

<Story name="Secondary" args={{ variant: 'secondary' }} {template} />
<Story name="Outline" args={{ variant: 'outline' }} {template} />
<Story name="Ghost" args={{ variant: 'ghost' }} {template} />
<Story name="Destructive" args={{ variant: 'destructive' }} {template} />
<Story name="Link" args={{ variant: 'link' }} {template} />

<Story name="Extra small" args={{ size: 'xs' }} {template} />
<Story name="Small" args={{ size: 'sm' }} {template} />
<Story name="Large" args={{ size: 'lg' }} {template} />

<Story name="Icon only" args={{ size: 'icon', variant: 'outline' }}>
	{#snippet template(args)}
		<Button {...args} aria-label="Flip board"><FlipVerticalIcon /></Button>
	{/snippet}
</Story>

<Story name="With icons">
	{#snippet template(args)}
		<div class="flex items-center gap-4">
			<Button {...args}><PlusIcon data-icon="inline-start" />New game</Button>
			<Button {...args} variant="outline">Next move<ArrowRightIcon data-icon="inline-end" /></Button>
		</div>
	{/snippet}
</Story>

<Story
	name="Disabled"
	args={{ disabled: true }}
	{template}
	play={async ({ args, canvasElement }) => {
		const button = within(canvasElement).getByRole('button', { name: 'Analyse game' });
		await expect(button).toBeDisabled();
		await userEvent.click(button, { pointerEventsCheck: 0 });
		await expect(args.onclick).not.toHaveBeenCalled();
	}}
/>

<Story
	name="Loading"
	args={{ loading: true }}
	{template}
	play={async ({ args, canvasElement }) => {
		const button = within(canvasElement).getByRole('button', { name: 'Analyse game' });
		await expect(button).toHaveAttribute('aria-busy', 'true');
		await expect(button).toHaveAttribute('aria-disabled', 'true');
		await userEvent.click(button);
		await expect(args.onclick).not.toHaveBeenCalled();
	}}
/>

<Story name="As link" args={{ href: '#games', variant: 'link' }}>
	{#snippet template(args)}
		<Button {...args}>Open game library</Button>
	{/snippet}
</Story>

<Story name="All variants and sizes" parameters={{ layout: 'padded', controls: { disable: true } }}>
	{#snippet template()}
		<div class="grid gap-4">
			{#each variants as variant (variant)}
				<div class="flex flex-wrap items-center gap-4">
					{#each textSizes as size (size)}
						<Button {variant} {size}>{variant} {size}</Button>
					{/each}
					{#each iconSizes as size (size)}
						<Button {variant} {size} aria-label={`Add (${variant}, ${size})`}><PlusIcon /></Button>
					{/each}
					<Button {variant} disabled>Disabled</Button>
					<Button {variant} loading>Loading</Button>
				</div>
			{/each}
		</div>
	{/snippet}
</Story>
