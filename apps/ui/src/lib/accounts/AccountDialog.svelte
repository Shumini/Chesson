<!--
	@component
	Adds an account, or changes one: the site, the player's name there, and which games to fetch (UF-02, FR-IMP-05).
	It stays open until the site knows the name.
-->
<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { tick, untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { SiteDto as Site, SpeedDto as Speed } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { formatSource, SPEEDS } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import DateInput from './DateInput.svelte';
	import { filtersText, NO_FILTERS, type Account, type Filters } from './format.ts';

	interface Props {
		open: boolean;
		/** The account to change. Without one, a new one is added. */
		account?: Account | null;
		/** Saves it, and returns why that failed, if it did. */
		onsave: (site: Site, name: string, filters: Filters) => Promise<string | null>;
		/** Gives up on saving, because the window is closed. */
		oncancel: () => void;
		onclose: () => void;
	}

	let { open, account = null, onsave, oncancel, onclose }: Props = $props();

	const sites: Site[] = ['chesscom', 'lichess'];
	const allSpeeds = Object.keys(SPEEDS) as Speed[];
	const RATED = { '': m.accounts_all(), rated: m.accounts_rated(), casual: m.accounts_casual() };

	// The window is made anew each time it opens.
	const before = untrack(() => account?.filters ?? NO_FILTERS);
	let site = $state<Site>(untrack(() => account?.site ?? 'chesscom'));
	let name = $state(untrack(() => account?.name ?? ''));
	let speeds = $state<Speed[]>(before.speeds.length > 0 ? [...before.speeds] : allSpeeds);
	let rated = $state<string>(before.rated === null ? '' : before.rated ? 'rated' : 'casual');
	let from = $state(before.from ?? '');
	let to = $state(before.to ?? '');

	let nameField = $state<HTMLElement | null>(null);
	let isSaving = $state(false);
	let error = $state<string | null>(null);

	const filters = $derived<Filters>({
		// All of them is no filter, so that games of an unknown speed come along.
		speeds: speeds.length === allSpeeds.length ? [] : speeds,
		rated: rated === '' ? null : rated === 'rated',
		from: from || null,
		to: to || null
	});

	let showsFilters = $state(untrack(() => filtersText(before) !== ''));
	const filterError = $derived.by(() => {
		if (speeds.length === 0) return m.accounts_no_speed();
		return from && to && from > to ? m.accounts_dates_reversed() : null;
	});

	async function save(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
		event.preventDefault();
		if (isSaving || name.trim() === '') return;
		const form = event.currentTarget;
		// Not `form.checkValidity()`: WebKit goes on calling a date invalid after the limit that it broke is gone.
		const hasHalfDate = [...form.querySelectorAll('input')].some((input) => input.validity.badInput);
		if (filterError !== null || hasHalfDate) {
			showsFilters = true;
			await tick();
			// The browser's own hint would cover the error.
			if (filterError === null) form.reportValidity();
			return;
		}
		isSaving = true;
		error = null;
		const problem = await onsave(site, name, filters);
		// Closed meanwhile, it must not close the window that is open now.
		if (!isSaving) return;
		isSaving = false;
		error = problem;
		if (problem === null) onclose();
	}

	function close() {
		if (isSaving) {
			isSaving = false;
			oncancel();
		}
		onclose();
	}
</script>

{#snippet choice(label: string, value: string)}
	<label class="flex min-h-7 items-center gap-2 pointer-coarse:min-h-12">
		<RadioGroup.Item {value} />
		{label}
	</label>
{/snippet}

<Dialog.Root bind:open={() => open, (value) => !value && close()}>
	<Dialog.Content
		onOpenAutoFocus={(event) => {
			event.preventDefault();
			nameField?.focus();
		}}
	>
		<Dialog.Header>
			<Dialog.Title>{account ? m.accounts_edit_title() : m.accounts_add()}</Dialog.Title>
			<Dialog.Description>
				{account
					? m.accounts_edit_about({ name: account.name, site: formatSource(account.site) })
					: m.accounts_add_about({ app: APP_NAME })}
			</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" novalidate onsubmit={save}>
			{#if !account}
				<RadioGroup.Root
					aria-label={m.accounts_site()}
					bind:value={() => site, (value) => (site = value as Site)}
				>
					{#each sites as site (site)}
						{@render choice(formatSource(site), site)}
					{/each}
				</RadioGroup.Root>
			{/if}
			<div class="grid gap-2">
				<label for="account-name" class="font-medium">
					{m.accounts_your_name_at({ site: formatSource(site) })}
				</label>
				<Input
					bind:ref={nameField}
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
			<details class="group rounded-sm border" bind:open={showsFilters}>
				<summary
					class="flex min-h-9 cursor-pointer items-center rounded-sm px-3 outline-none focus-visible:ring-3 focus-visible:ring-ring pointer-coarse:min-h-12"
				>
					<span class="font-medium">{m.accounts_which_games()}</span>
					<span class="me-2 ms-auto text-end text-muted-foreground">
						{filtersText(filters) || m.accounts_all_games()}
					</span>
					<ChevronDownIcon class="size-4 shrink-0 group-open:rotate-180" aria-hidden="true" />
				</summary>
				<div class="grid gap-4 border-t p-3">
					<fieldset>
						<legend class="sr-only">{m.accounts_time_controls()}</legend>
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
					</fieldset>
					<RadioGroup.Root aria-label={m.accounts_rated_or_casual()} class="gap-x-4" bind:value={rated}>
						{#each Object.entries(RATED) as [value, label] (value)}
							{@render choice(label, value)}
						{/each}
					</RadioGroup.Root>
					<div class="grid grid-cols-2 gap-2">
						<DateInput label={m.accounts_from()} max={to} bind:value={from} />
						<DateInput label={m.accounts_until()} min={from} bind:value={to} />
					</div>
					{#if filterError}
						<p class="text-destructive" role="alert">{filterError}</p>
					{/if}
					<p class="text-muted-foreground">{m.accounts_variants_left_out()}</p>
				</div>
			</details>
			<Dialog.Footer>
				<Button variant="outline" onclick={close}>{m.common_cancel()}</Button>
				<Button type="submit" disabled={isSaving || name.trim() === ''}>
					{#if isSaving}
						{m.accounts_looking_up()}
					{:else}
						{account ? m.accounts_save() : m.accounts_fetch()}
					{/if}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
