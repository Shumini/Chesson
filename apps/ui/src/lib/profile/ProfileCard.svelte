<!--
	@component
	Who the player is, on the Settings screen (FR-APP-18): their name, their accounts, and the names they play under at
	clubs and tournaments. In games, each of these names is the player (FR-IMP-10).
-->
<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';
	import type { ProfileDto_Serialize as Profile } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		/** `null` while it is being read. */
		profile: Profile | null;
		error?: string | null;
		onname: (name: string) => void;
		/** Adds a name of a club or a tournament, or removes it. */
		onmark: (name: string, mine: boolean) => void;
		/** The player's accounts. */
		children: Snippet;
	}

	let { profile, error = null, onname, onmark, children }: Props = $props();

	const id = $props.id();

	const savedName = $derived(profile?.name ?? '');
	/** What is typed. Another club name leaves it as it is, because only a new saved name replaces it. */
	let name = $derived(savedName);
	const isNew = $derived(name.trim() !== savedName);
	let otherName = $state('');
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.profile_title()}</h2></Card.Title>
		<Card.Description>{m.profile_about()}</Card.Description>
	</Card.Header>
	<Card.Content class="grid gap-4 compact:gap-3">
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		<form
			class="grid gap-2"
			onsubmit={(event) => {
				event.preventDefault();
				if (isNew) onname(name);
			}}
		>
			<label for="{id}-name" class="font-medium">{m.profile_name()}</label>
			<div class="flex gap-2">
				<Input
					id="{id}-name"
					autocomplete="off"
					spellcheck={false}
					disabled={profile === null}
					bind:value={name}
				/>
				<Button type="submit" variant="outline" disabled={profile === null || !isNew}>
					{m.profile_save()}
				</Button>
			</div>
		</form>
		{@render children()}
		<section class="grid gap-4 border-t pt-4 compact:gap-3 compact:pt-3" aria-labelledby="{id}-names">
			<div>
				<h3 id="{id}-names" class="text-base font-bold">{m.names_title()}</h3>
				<p class="text-muted-foreground">{m.names_about()}</p>
			</div>
			{#if profile && profile.otherNames.length > 0}
				<ul class="divide-y rounded-sm border">
					{#each profile.otherNames as mine (mine)}
						<li class="flex items-center gap-2 py-1 pe-1 ps-3 compact:py-0">
							<span class="me-auto wrap-anywhere">{mine}</span>
							<Button
								variant="ghost"
								size="icon-xs"
								aria-label={m.names_remove({ name: mine })}
								onclick={() => onmark(mine, false)}
							>
								<XIcon />
							</Button>
						</li>
					{/each}
				</ul>
			{/if}
			<form
				class="flex gap-2"
				onsubmit={(event) => {
					event.preventDefault();
					if (otherName.trim() === '') return;
					onmark(otherName, true);
					otherName = '';
				}}
			>
				<Input
					aria-labelledby="{id}-names"
					placeholder={m.names_name()}
					autocomplete="off"
					spellcheck={false}
					bind:value={otherName}
				/>
				<Button type="submit" variant="outline">{m.names_add()}</Button>
			</form>
		</section>
	</Card.Content>
</Card.Root>
