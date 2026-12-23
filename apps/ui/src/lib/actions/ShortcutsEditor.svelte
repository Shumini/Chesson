<!--
	@component
	Changes the keyboard shortcuts (FR-APP-05). The player chooses an action and presses its new keys. Keys that another
	action has are refused, with the name of that action.
-->
<script lang="ts">
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import { tick } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { actionIds, catalogue, GROUPS, type ActionId } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { isApple, shortcutOf, type Unusable } from './keys.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	interface Props {
		open: boolean;
	}

	let { open = $bindable() }: Props = $props();

	const uid = $props.id();
	const groups = [...new Set(actionIds.map((id) => catalogue[id].group))].map((group) => ({
		name: GROUPS[group],
		ids: actionIds.filter((id) => catalogue[id].group === group)
	}));

	/** The action whose new keys are awaited. */
	let waiting = $state<ActionId | null>(null);
	/** Why the last keys were refused. */
	let refused = $state<{ id: ActionId; reason: string } | null>(null);
	/** For screen readers. */
	let news = $state('');

	const buttonOf = (id: ActionId) => `${uid}-${id}`;
	const focus: Attachment<HTMLElement> = (field) => field.focus();

	function start(id: ActionId) {
		waiting = id;
		refused = null;
		news = '';
	}

	/** Ends the waiting, and puts the focus back where it was. */
	async function stop(id: ActionId) {
		waiting = null;
		refused = null;
		await tick();
		document.getElementById(buttonOf(id))?.focus();
	}

	const reasonOf = (unusable: Unusable): string => {
		switch (unusable) {
			case 'modifier':
				return isApple() ? m.shortcuts_unusable_modifier_apple() : m.shortcuts_unusable_modifier();
			case 'key':
				return m.shortcuts_unusable_key();
			case 'system':
				return m.shortcuts_unusable_system();
		}
	};
	const taken = (other: ActionId) => m.shortcuts_taken({ action: catalogue[other].label });

	function onkeydown(event: KeyboardEvent, id: ActionId) {
		// Tab leaves the field, as any other.
		if (event.key === 'Tab') return;
		event.preventDefault();
		event.stopPropagation();
		if (event.repeat || event.isComposing) return;
		if (event.key === 'Escape') return void stop(id);

		const pressed = shortcutOf(event);
		if (pressed === null) return;
		if ('unusable' in pressed) {
			refused = { id, reason: reasonOf(pressed.unusable) };
			return;
		}
		const other = shortcuts.change(id, pressed.shortcut);
		if (other) {
			refused = { id, reason: taken(other) };
			return;
		}
		news = m.shortcuts_changed({ action: catalogue[id].label });
		void stop(id);
	}

	function reset(id: ActionId) {
		const other = shortcuts.reset(id);
		refused = other && { id, reason: taken(other) };
		if (other) return;
		news = m.shortcuts_put_back({ action: catalogue[id].label });
		// Its own button is gone.
		document.getElementById(buttonOf(id))?.focus();
	}

	function resetAll() {
		shortcuts.resetAll();
		refused = null;
		news = m.shortcuts_all_put_back();
	}
</script>

<Dialog.Root
	bind:open
	onOpenChange={() => {
		waiting = refused = null;
		news = '';
	}}
>
	<!-- While keys are awaited, Escape only ends that. -->
	<Dialog.Content class="sm:max-w-xl" onEscapeKeydown={(event) => waiting && event.preventDefault()}>
		<Dialog.Header>
			<Dialog.Title>{m.shortcuts_change()}</Dialog.Title>
			<Dialog.Description>{m.shortcuts_change_help()}</Dialog.Description>
		</Dialog.Header>
		<p class="sr-only" role="status">{news}</p>
		{#each groups as { name, ids } (name)}
			<section class="grid gap-2" aria-labelledby="{uid}-{name}">
				<h3 id="{uid}-{name}" class="font-medium text-muted-foreground">{name}</h3>
				<ul class="divide-y rounded-sm border">
					{#each ids as id (id)}
						{@const { label } = catalogue[id]}
						{@const keys = shortcuts.keys(id)}
						<li
							class="flex flex-wrap items-center justify-end gap-x-3 gap-y-1 px-3 py-1"
							onfocusout={({ currentTarget, target, relatedTarget }) => {
								// The button gives way to the field.
								if (waiting !== id || (target instanceof Element && target.id === buttonOf(id))) return;
								if (relatedTarget instanceof Node && currentTarget.contains(relatedTarget)) return;
								waiting = refused = null;
							}}
						>
							<span class="min-w-min flex-1 basis-1/3">{label}</span>
							{#if waiting === id}
								<div class="flex min-w-0 items-center gap-1">
									<Input
										{@attach focus}
										readonly
										aria-label={m.shortcuts_new({ action: label })}
										aria-invalid={refused?.id === id}
										aria-describedby={refused?.id === id ? `${uid}-refused` : undefined}
										placeholder={m.shortcuts_press()}
										onkeydown={(event) => onkeydown(event, id)}
									/>
									<Button variant="ghost" size="xs" onclick={() => void stop(id)}>{m.common_cancel()}</Button>
								</div>
							{:else}
								<div class="flex items-center gap-1">
									{#if keys}<Keys {keys} />{:else}<span class="text-muted-foreground">
											{m.shortcuts_none()}
										</span>{/if}
									{#if shortcuts.isChanged(id)}
										<Button
											variant="ghost"
											size="icon-xs"
											aria-label={m.shortcuts_reset_of({ action: label })}
											title={m.shortcuts_reset_of({ action: label })}
											onclick={() => reset(id)}
										>
											<Undo2Icon class="rtl:-scale-x-100" />
										</Button>
									{/if}
									<Button
										id={buttonOf(id)}
										variant="ghost"
										size="xs"
										aria-label={m.shortcuts_change_of({ action: label })}
										onclick={() => start(id)}
									>
										{m.shortcuts_change_one()}
									</Button>
								</div>
							{/if}
							{#if refused?.id === id}
								<p id="{uid}-refused" class="basis-full pb-1 text-destructive" role="alert">
									{refused.reason}
								</p>
							{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/each}
		<Dialog.Footer>
			<Button variant="outline" disabled={!shortcuts.areChanged} onclick={resetAll}>
				{m.shortcuts_reset_all()}
			</Button>
			<Button onclick={() => (open = false)}>{m.common_done()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
