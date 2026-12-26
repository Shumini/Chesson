<!--
	@component
	What the player sees instead of the app when their library can't be used (NFR-REL-08, UF-16): what is wrong, and the
	ways out of it. The latest backup comes first.
-->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { formatMoment } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Backup } from './backups.svelte.ts';
	import type { LibraryProblem } from './recovery.svelte.ts';

	interface Props {
		problem: LibraryProblem;
		/** Why the last way out didn't work. */
		error?: string | null;
		/** Meanwhile nothing else can be done, because the app would start again. */
		isRescuing?: boolean;
		/** How many games were saved from the damaged library. */
		rescued?: number | null;
		isStarting?: boolean;
		/** Shows what is in a backup, before it is restored. */
		onlook: (backup: Backup) => void;
		onchoose: () => void;
		onretry: () => void;
		onrescue: () => void;
		onempty: () => void;
		onreport: () => void;
	}

	let {
		problem,
		error = null,
		isRescuing = false,
		rescued = null,
		isStarting = false,
		onlook,
		onchoose,
		onretry,
		onrescue,
		onempty,
		onreport
	}: Props = $props();

	const TITLES: Record<LibraryProblem['kind'], string> = {
		damaged: m.recovery_damaged(),
		missing: m.recovery_missing(),
		tooNew: m.recovery_too_new({ app: APP_NAME }),
		other: m.recovery_other({ app: APP_NAME })
	};
	const movedTo = $derived(problem.movedTo);
	const title = $derived(
		problem.kind === 'missing' && movedTo !== null
			? m.recovery_missing_moved({ app: APP_NAME })
			: TITLES[problem.kind]
	);
	const about = $derived.by(() => {
		switch (problem.kind) {
			case 'damaged':
				return m.recovery_damaged_about({ app: APP_NAME });
			case 'missing':
				return movedTo === null
					? m.recovery_missing_about({ app: APP_NAME })
					: m.recovery_missing_moved_about({ folder: movedTo });
			case 'tooNew':
				return m.recovery_too_new_about({ app: APP_NAME });
			case 'other':
				return m.recovery_other_about({ reason: problem.reason });
		}
	});
	const latest = $derived(problem.latest);
	/** Looking again helps when the file itself is fine. */
	const canRetry = $derived(problem.kind !== 'damaged');
	/** Nobody should give up a library that only this version can't open, or not now. */
	const canStartEmpty = $derived(problem.kind === 'damaged' || problem.kind === 'missing');

	let isAsked = $state(false);

	const focus: Attachment<HTMLElement> = (heading) => heading.focus();
</script>

<main
	data-slot="recovery"
	class="flex size-full flex-col items-center justify-center-safe overflow-y-auto bg-background p-4 text-foreground sm:p-6"
>
	<div
		class="grid w-full max-w-xl grid-cols-1 gap-6 rounded-lg bg-card p-4 text-card-foreground shadow-2 sm:p-6"
	>
		<header class="grid gap-2">
			<!-- A screen reader reads on from here, because this can take the place of an open screen. -->
			<h1 tabindex="-1" class="text-2xl font-bold text-balance outline-none" {@attach focus}>
				{title}
			</h1>
			<p class="wrap-anywhere text-muted-foreground">{about}</p>
		</header>

		{#if canRetry}
			<Button size="lg" class="justify-self-start" onclick={onretry}>{m.recovery_retry()}</Button>
		{/if}

		<section class="grid gap-3">
			{#if latest}
				{@const { madeAt, games } = latest.contents}
				{@const count = m.common_games({ count: games })}
				<div>
					<h2 class="font-medium">{m.recovery_latest()}</h2>
					<p class="text-muted-foreground tabular-nums">
						{madeAt === null ? count : m.recovery_latest_is({ date: formatMoment(madeAt), games: count })}
					</p>
				</div>
			{:else}
				<p class="text-muted-foreground">{m.recovery_no_backup()}</p>
			{/if}
			<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
				{#if latest}
					<Button
						size="lg"
						variant={canRetry ? 'outline' : 'default'}
						disabled={isRescuing}
						onclick={() => onlook(latest)}
					>
						{m.recovery_restore()}
					</Button>
				{/if}
				<Button size="lg" variant="outline" disabled={isRescuing} onclick={onchoose}>
					{latest ? m.recovery_choose() : m.recovery_choose_first()}
				</Button>
			</div>
		</section>

		{#if canStartEmpty}
			<section class="grid gap-3 border-t pt-4">
				<h2 class="font-medium">{m.recovery_more()}</h2>
				<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
					{#if problem.kind === 'damaged'}
						<Button variant="outline" disabled={isRescuing} onclick={onrescue}>
							{isRescuing ? m.recovery_rescuing() : m.recovery_rescue()}
						</Button>
					{/if}
					<Button variant="outline" disabled={isRescuing} onclick={() => (isAsked = true)}>
						{m.recovery_empty()}
					</Button>
				</div>
				<p role="status" class="empty:hidden">
					{#if rescued !== null}
						{rescued === 0 ? m.recovery_rescued_none() : m.recovery_rescued({ count: rescued })}
					{/if}
				</p>
			</section>
		{/if}

		<!-- Here nothing else of the app can be reached. -->
		<Button variant="link" class="min-h-9 justify-self-start px-0" disabled={isRescuing} onclick={onreport}>
			{m.report_title()}
		</Button>

		{#if error && !isAsked}<p class="wrap-anywhere text-destructive" role="alert">{error}</p>{/if}
	</div>
</main>

<Dialog.Root bind:open={() => isAsked, (value) => (isAsked = value || isStarting)}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.recovery_empty_title()}</Dialog.Title>
			<Dialog.Description>
				{movedTo === null
					? m.recovery_empty_about({ app: APP_NAME })
					: m.recovery_empty_moved_about({ app: APP_NAME, folder: movedTo })}
			</Dialog.Description>
		</Dialog.Header>
		{#if error}<p class="wrap-anywhere text-destructive" role="alert">{error}</p>{/if}
		<Dialog.Footer>
			<Button variant="outline" disabled={isStarting} onclick={() => (isAsked = false)}>
				{m.common_cancel()}
			</Button>
			<Button variant="destructive" disabled={isStarting} onclick={onempty}>{m.recovery_empty_now()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
