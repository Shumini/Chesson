<!--
	@component
	Adds an account, or changes one: the site, the player's name there, and which games to fetch (UF-02, FR-IMP-05).
	It stays open until the site knows the name.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { untrack } from 'svelte';
	import type { SiteDto as Site, SpeedDto as Speed } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { formatSource, SPEEDS } from '#lib/library/format.ts';
	import { filtersText, NO_FILTERS, type Account, type Filters } from './format.ts';

	interface Props {
		open: boolean;
		/** The account to change. Without one, a new one is added. */
		account?: Account | null;
		/** Saves it, and returns why that failed, if it did. */
		onsave: (site: Site, name: string, filters: Filters) => Promise<string | null>;
		onclose: () => void;
	}

	let { open, account = null, onsave, onclose }: Props = $props();

	const sites: Site[] = ['chesscom', 'lichess'];
	const allSpeeds = Object.keys(SPEEDS) as Speed[];
	const RATED = { '': 'All', rated: 'Rated', casual: 'Casual' };

	// The window is made anew each time it opens.
	const before = untrack(() => account?.filters ?? NO_FILTERS);
	let site = $state<Site>(untrack(() => account?.site ?? 'chesscom'));
	let name = $state(untrack(() => account?.name ?? ''));
	let speeds = $state<Speed[]>(before.speeds.length > 0 ? [...before.speeds] : allSpeeds);
	let rated = $state<string>(before.rated === null ? '' : before.rated ? 'rated' : 'casual');
	let from = $state(before.from ?? '');
	let to = $state(before.to ?? '');

	let isSaving = $state(false);
	let error = $state<string | null>(null);

	const filters = $derived<Filters>({
		// All of them is no filter, so that games of an unknown speed come along.
		speeds: speeds.length === allSpeeds.length ? [] : speeds,
		rated: rated === '' ? null : rated === 'rated',
		from: from || null,
		to: to || null
	});

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (isSaving || name.trim() === '' || speeds.length === 0) return;
		isSaving = true;
		error = null;
		error = await onsave(site, name, filters);
		isSaving = false;
		if (error === null) onclose();
	}
</script>

{#snippet choice(label: string, value: string)}
	<label class="flex min-h-7 items-center gap-2 pointer-coarse:min-h-12">
		<RadioGroup.Item {value} />
		{label}
	</label>
{/snippet}

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{account ? 'Edit account' : 'Add an account'}</Dialog.Title>
			<Dialog.Description>
				{#if account}
					{account.name} at {formatSource(account.site)}. After a change, all of its games are looked through
					again.
				{:else}
					Your name is enough. Chesson reads your public games and never asks for a password.
				{/if}
			</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={save}>
			{#if !account}
				<RadioGroup.Root aria-label="Site" bind:value={() => site, (value) => (site = value as Site)}>
					{#each sites as site (site)}
						{@render choice(formatSource(site), site)}
					{/each}
				</RadioGroup.Root>
			{/if}
			<div class="grid gap-2">
				<label for="account-name" class="font-medium">Your name at {formatSource(site)}</label>
				<Input
					id="account-name"
					autocapitalize="off"
					autocomplete="off"
					autocorrect="off"
					spellcheck={false}
					aria-invalid={error !== null}
					aria-describedby={error === null ? undefined : 'account-error'}
					bind:value={name}
					oninput={() => (error = null)}
				/>
				{#if error}
					<p id="account-error" class="text-destructive" role="alert">{error}</p>
				{/if}
			</div>
			<details class="group rounded-sm border" open={filtersText(before) !== ''}>
				<summary
					class="flex min-h-9 cursor-pointer items-center rounded-sm px-3 outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
				>
					<span class="font-medium">Which games</span>
					<span class="mr-2 ml-auto text-right text-muted-foreground">{filtersText(filters) || 'All'}</span>
					<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
				</summary>
				<div class="grid gap-4 border-t p-3">
					<fieldset aria-describedby={speeds.length === 0 ? 'no-speed' : undefined}>
						<legend class="sr-only">Time controls</legend>
						<div class="flex flex-wrap gap-x-4 gap-y-1">
							{#each allSpeeds as speed (speed)}
								<label class="flex min-h-7 items-center gap-2 pointer-coarse:min-h-12">
									<Checkbox
										bind:checked={
											() => speeds.includes(speed),
											(checked) =>
												(speeds = allSpeeds.filter((s) => (s === speed ? checked : speeds.includes(s))))
										}
									/>
									{SPEEDS[speed]}
								</label>
							{/each}
						</div>
						{#if speeds.length === 0}
							<p id="no-speed" class="text-destructive">Choose at least one.</p>
						{/if}
					</fieldset>
					<RadioGroup.Root aria-label="Rated or casual" class="gap-x-4" bind:value={rated}>
						{#each Object.entries(RATED) as [value, label] (value)}
							{@render choice(label, value)}
						{/each}
					</RadioGroup.Root>
					<div class="grid grid-cols-2 gap-2">
						<label class="grid gap-1">
							From
							<Input type="date" max={to || undefined} bind:value={from} />
						</label>
						<label class="grid gap-1">
							Until
							<Input type="date" min={from || undefined} bind:value={to} />
						</label>
					</div>
					<p class="text-muted-foreground">Chess variants are always left out.</p>
				</div>
			</details>
			<Dialog.Footer>
				<Button variant="outline" onclick={onclose}>Cancel</Button>
				<Button type="submit" disabled={isSaving || name.trim() === '' || speeds.length === 0}>
					{#if isSaving}
						Looking up your name…
					{:else}
						{account ? 'Save' : 'Fetch my games'}
					{/if}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
