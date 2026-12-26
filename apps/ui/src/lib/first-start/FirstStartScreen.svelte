<!--
	@component
	What a new player sees before Today (UF-01, FR-APP-02): a welcome, their names at the sites where they play, and how
	they want to train. Every question can be skipped, and nothing explains the rules of chess.
-->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import Segments from '#lib/design/Segments.svelte';
	import { formatBytes, formatTime } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { STARTER_BYTES } from '#lib/puzzles/format.ts';
	import Pieces from '#lib/shell/Pieces.svelte';
	import type { Answers, Goals } from './first-start.svelte.ts';
	import { NameCheck, type Ask } from './name-check.svelte.ts';
	import NameField from './NameField.svelte';

	interface Props {
		/** Asks a site for a name. */
		onask: Ask;
		/** Keeps the answers, and returns why that failed, if it did. */
		onfinish: (answers: Answers) => Promise<string | null>;
	}

	let { onask, onfinish }: Props = $props();

	type Strength = Goals['strength'];
	const strengths: { value: Strength; label: string }[] = [
		{ value: 'below1200', label: m.first_start_strength_between({ from: 800, to: 1200 }) },
		{ value: 'below1600', label: m.first_start_strength_between({ from: 1200, to: 1600 }) },
		{ value: 'below2000', label: m.first_start_strength_between({ from: 1600, to: 2000 }) },
		{ value: 'from2000', label: m.first_start_strength_from({ from: 2000 }) }
	];
	const times = [15, 30, 45].map((minutes) => ({ value: `${minutes}`, label: formatTime(60 * minutes) }));

	const checks = untrack(() => [new NameCheck('chesscom', onask), new NameCheck('lichess', onask)]);
	let step = $state<'welcome' | 'accounts' | 'goals'>('welcome');
	let strength = $state<Strength>('below1600');
	let minutes = $state('30');
	let isSaving = $state(false);
	let error = $state<string | null>(null);

	const size = formatBytes(STARTER_BYTES);
	/** Whether there are games to fetch. A name that nobody has brings none. */
	const hasGames = $derived(checks.some(({ wanted }) => wanted !== null));
	const isBlank = $derived(checks.every(({ text }) => text.trim() === ''));

	let heading = $state<HTMLElement>();

	async function go(to: typeof step) {
		step = to;
		await tick();
		// A screen reader reads on from here.
		heading?.focus();
	}

	async function finish(goals: Goals | null) {
		if (isSaving) return;
		isSaving = true;
		const names = checks.flatMap(({ site, wanted }) => (wanted === null ? [] : [{ site, name: wanted }]));
		error = await onfinish({ names, goals });
		isSaving = false;
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		if (step === 'welcome') void go('accounts');
		else if (step === 'accounts') void go('goals');
		else void finish({ strength, minutes: Number(minutes) });
	}
</script>

{#snippet title(text: string)}
	<h1 bind:this={heading} tabindex="-1" class="text-2xl font-bold text-balance outline-none">{text}</h1>
{/snippet}

{#snippet question(number: number, text: string)}
	<header class="grid gap-1">
		<p class="text-sm text-muted-foreground">{m.first_start_step({ step: number, steps: 2 })}</p>
		{@render title(text)}
	</header>
{/snippet}

{#snippet back(to: typeof step)}
	<Button size="lg" variant="ghost" class="me-auto" onclick={() => void go(to)}>
		{m.first_start_back()}
	</Button>
{/snippet}

<main
	data-slot="first-start"
	data-step={step}
	class="flex size-full flex-col items-center justify-center-safe overflow-y-auto bg-background p-4 text-foreground sm:p-6"
>
	<form
		novalidate
		onsubmit={submit}
		class={[
			'grid w-full max-w-xl grid-cols-1 gap-6',
			step === 'welcome'
				? 'justify-items-center text-center'
				: 'rounded-lg bg-card p-4 text-card-foreground shadow-2 sm:p-6'
		]}
	>
		{#if step === 'welcome'}
			<Pieces />
			<div class="grid justify-items-center gap-2">
				{@render title(m.first_start_welcome({ app: APP_NAME }))}
				<p class="max-w-md text-balance">{m.first_start_about({ app: APP_NAME })}</p>
				<p class="max-w-md text-sm text-balance text-muted-foreground">{m.first_start_local()}</p>
			</div>
			<Button type="submit" size="lg">{m.first_start_continue()}</Button>
		{:else if step === 'accounts'}
			{@render question(1, m.first_start_accounts())}
			<p class="text-muted-foreground">{m.first_start_accounts_about({ app: APP_NAME })}</p>
			<div class="grid gap-3">
				{#each checks as check (check.site)}<NameField {check} />{/each}
			</div>
			<div class="flex flex-wrap items-center gap-2 pointer-coarse:gap-3">
				{@render back('welcome')}
				<Button type="submit" size="lg">
					{isBlank ? m.first_start_skip() : m.first_start_continue()}
				</Button>
			</div>
		{:else}
			{@render question(2, m.first_start_goals())}
			<Segments
				label={m.first_start_strength()}
				help={m.first_start_strength_help()}
				options={strengths}
				bind:value={strength}
			/>
			<Segments label={m.first_start_minutes()} options={times} bind:value={minutes} />
			<p class="text-sm text-muted-foreground">
				{hasGames
					? m.first_start_downloads_games({ app: APP_NAME, size })
					: m.first_start_downloads({ app: APP_NAME, size })}
			</p>
			{#if error}<p class="text-destructive" role="alert">{error}</p>{/if}
			<div class="flex flex-wrap items-center gap-2 pointer-coarse:gap-3">
				{@render back('accounts')}
				<Button size="lg" variant="outline" disabled={isSaving} onclick={() => void finish(null)}>
					{m.first_start_skip()}
				</Button>
				<Button type="submit" size="lg" disabled={isSaving}>{m.first_start_start()}</Button>
			</div>
		{/if}
	</form>
</main>
