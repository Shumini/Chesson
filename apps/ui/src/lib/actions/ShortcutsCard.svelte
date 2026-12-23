<!--
	@component
	The keyboard shortcuts on the Settings screen (FR-APP-05): every action with its keys, in the groups of the shortcuts
	sheet. The player chooses an action and presses its new keys. Keys that another action has are refused, with the name
	of that action.
-->
<script lang="ts">
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import { tick } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { catalogue, type ActionId } from './catalogue.ts';
	import Keys from './Keys.svelte';
	import { isApple, shortcutOf, type Unusable } from './keys.ts';
	import { shortcuts } from './shortcuts.svelte.ts';

	const uid = $props.id();

	/** The action whose new keys are awaited. */
	let waiting = $state<ActionId | null>(null);
	/** Why the last keys were refused. */
	let refused = $state<{ id: ActionId; reason: string } | null>(null);
	/** The field for the new keys, and Cancel. */
	let controls = $state<HTMLElement>();
	/** The mouse button is down. */
	let isPressing = false;
	/** For screen readers. */
	let news = $state('');

	const buttonOf = (id: ActionId) => `${uid}-${id}`;
	const focus: Attachment<HTMLElement> = (field) => field.focus();

	function start(id: ActionId) {
		waiting = id;
		refused = null;
		news = '';
	}

	/** Puts the focus on the action's button, once its row is where it belongs: other keys can move it to another group. */
	async function focusButton(id: ActionId) {
		await tick();
		document.getElementById(buttonOf(id))?.focus();
	}

	/** Ends the waiting, and puts the focus back where it was. */
	function stop(id: ActionId) {
		waiting = null;
		refused = null;
		void focusButton(id);
	}

	/**
	 * A click somewhere else ends the waiting. It does so as it arrives, and not when the mouse button goes down: the rows
	 * below would move up under the pointer, and the click would miss what it was meant for.
	 */
	function onclickcapture({ target }: MouseEvent) {
		if (waiting && !(target instanceof Node && controls?.contains(target))) waiting = refused = null;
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
		if (event.key === 'Escape') return stop(id);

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
		stop(id);
	}

	function reset(id: ActionId) {
		const other = shortcuts.reset(id);
		refused = other && { id, reason: taken(other) };
		if (other) return;
		news = m.shortcuts_put_back({ action: catalogue[id].label });
		// Its own button is gone.
		void focusButton(id);
	}

	function resetAll() {
		if (!shortcuts.areChanged) return;
		shortcuts.resetAll();
		refused = null;
		news = m.shortcuts_all_put_back();
	}
</script>

<svelte:window
	onmousedowncapture={({ button }) => (isPressing = button === 0)}
	onmouseupcapture={() => (isPressing = false)}
	{onclickcapture}
/>

<Card.Root>
	<Card.Header>
		<Card.Title><h2>{m.action_show_shortcuts()}</h2></Card.Title>
		<Card.Description>{m.shortcuts_change_help()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		<p class="sr-only" role="status">{news}</p>
		{#each shortcuts.groups.filter(({ actions }) => actions.length > 0) as group (group.id)}
			<section class="grid gap-2" aria-labelledby="{uid}-{group.id}">
				<h3 id="{uid}-{group.id}" class="font-medium">{group.name}</h3>
				<ul class="divide-y rounded-sm border">
					{#each group.actions as id (id)}
						{@const { label } = catalogue[id]}
						{@const keys = shortcuts.keys(id)}
						<li class="flex flex-wrap items-center justify-end gap-x-3 gap-y-1 py-1 pe-1 ps-3 compact:py-0">
							<span class="min-w-min flex-1 basis-1/3">{label}</span>
							{#if waiting === id}
								<div
									bind:this={controls}
									class="flex min-w-0 items-center gap-1"
									onfocusout={({ currentTarget, relatedTarget }) => {
										if (waiting !== id || isPressing) return;
										if (relatedTarget instanceof Node && currentTarget.contains(relatedTarget)) return;
										waiting = refused = null;
									}}
								>
									<Input
										{@attach focus}
										readonly
										aria-label={m.shortcuts_new({ action: label })}
										aria-invalid={refused?.id === id}
										aria-describedby={refused?.id === id ? `${uid}-refused` : undefined}
										placeholder={m.shortcuts_press()}
										onkeydown={(event) => onkeydown(event, id)}
									/>
									<Button variant="ghost" size="xs" onclick={() => stop(id)}>{m.common_cancel()}</Button>
								</div>
							{:else}
								<div class="flex flex-wrap items-center justify-end gap-1">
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
		<!-- It keeps the focus after it has put all of them back. -->
		<Button
			variant="outline"
			class="justify-self-start aria-disabled:opacity-50"
			aria-disabled={!shortcuts.areChanged}
			onclick={resetAll}
		>
			{m.shortcuts_reset_all()}
		</Button>
	</Card.Content>
</Card.Root>
