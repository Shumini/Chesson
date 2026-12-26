<!--
	@component
	The import window (UF-02): choose files, a folder or pasted text, see how many games there are, import them, and
	read what happened. It shows the state it is given. Closing it doesn't stop a running import.
-->
<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file';
	import FolderIcon from '@lucide/svelte/icons/folder';
	import GlobeIcon from '@lucide/svelte/icons/globe';
	import { untrack } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { ImportStateDto_Serialize as ImportState } from '#lib/bindings.ts';
	import { copyText } from '#lib/clipboard.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { games, gamesAdded, isLarge, place, reportText, summary } from './report.ts';

	interface Props {
		state: ImportState;
		open: boolean;
		/** The players in the offer who are the person using the app. */
		mine?: string[];
		/** Why the last request was refused. */
		error?: string | null;
		// A window that only shows a report needs none of these.
		/** Adds an account, whose games are then fetched. */
		onaccount?: () => void;
		onchoose?: (folder: boolean) => void;
		onpaste?: (text: string) => void;
		/** Marks a player as the person using the app, or no longer. */
		onmark?: (name: string, mine: boolean) => void;
		onstart?: () => void;
		/** Stops the count or the import, or drops the offer. */
		oncancel?: () => void;
		onclose: () => void;
		/** Shows the games, after an import that brought some. */
		ongames?: () => void;
		/** Has all games reviewed, after an import that brought many. */
		onreviewall?: () => void;
	}

	let {
		state: latest,
		open,
		mine = [],
		error = null,
		onaccount,
		onchoose,
		onpaste,
		onmark,
		onstart,
		oncancel,
		onclose,
		ongames,
		onreviewall
	}: Props = $props();

	/** More broken games than this are only in the copied report. */
	const MAX_SHOWN = 100;

	let text = $state('');
	/** The state to show. It stays the same while the window fades out. */
	let current = $state.raw(untrack(() => latest));
	$effect.pre(() => {
		if (open) current = latest;
	});

	const title = $derived.by(() => {
		switch (current.kind) {
			case 'importing':
				return m.import_title_running();
			case 'done':
				return current.report.end.kind === 'finished' ? m.import_title_finished() : m.import_title_stopped();
			default:
				return m.import_title();
		}
	});
	const source = $derived.by(() => {
		if (current.kind !== 'ready' && current.kind !== 'importing') return '';
		const { names, fileCount } = current.offer;
		if (fileCount === 0) return m.import_pasted_text();
		const more = fileCount - names.length;
		return more > 0 ? m.common_count_and_more({ names: joined(names), count: more }) : joined(names);
	});
	const problems = $derived.by(() => {
		if (current.kind === 'ready')
			return current.offer.unreadable.map(({ path, reason }) => ({ where: path, reason }));
		if (current.kind !== 'done') return [];
		return [
			...current.report.unreadable.map(({ path, reason }) => ({ where: path, reason })),
			...current.report.broken.map((game) => ({ where: place(game), reason: game.reason }))
		];
	});
	const problemCount = $derived(
		current.kind === 'done'
			? current.report.unreadable.length + current.report.totals.broken
			: problems.length
	);

	/** The next step takes the focus when its state comes up, so that Enter goes on and never cancels. */
	const focus: Attachment<HTMLElement> = (button) => button.focus();

	async function copyReport() {
		if (current.kind !== 'done') return;
		const { report } = current;
		await copyText(async () => reportText(report), m.common_report_copied(), m.common_report_not_copied());
	}
</script>

{#snippet problemList()}
	{#if problems.length > 0}
		<ScrollArea class="flex max-h-72 flex-col rounded-sm border" viewportLabel={m.common_problems()}>
			<ul class="grid gap-2 p-3">
				{#each problems.slice(0, MAX_SHOWN) as { where, reason }, i (i)}
					<li>
						<p class="font-medium wrap-anywhere">{where}</p>
						<p class="wrap-anywhere text-muted-foreground">{reason}</p>
					</li>
				{/each}
				{#if problemCount > MAX_SHOWN}
					<li class="text-muted-foreground">
						{m.import_more_problems({ count: problemCount - MAX_SHOWN })}
					</li>
				{/if}
			</ul>
		</ScrollArea>
	{/if}
{/snippet}

<Dialog.Root bind:open={() => open, (value) => !value && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
			<Dialog.Description>
				{#if current.kind === 'idle'}
					{m.import_about()}
				{:else if current.kind === 'counting'}
					{m.import_counting()}
				{:else if current.kind === 'done'}
					{m.common_sentence({ text: summary(current.report) })}
				{:else}
					<span class="wrap-anywhere">{source}</span>
				{/if}
			</Dialog.Description>
		</Dialog.Header>

		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}

		{#if current.kind === 'idle'}
			<div class="@container">
				<div class="grid gap-2 @2xs:grid-cols-2">
					<Button variant="outline" class="@2xs:col-span-2" onclick={onaccount}>
						<GlobeIcon data-icon="inline-start" />{m.import_accounts()}
					</Button>
					<Button variant="outline" onclick={() => onchoose?.(false)}>
						<FileIcon data-icon="inline-start" />{m.import_choose_files()}
					</Button>
					<Button variant="outline" onclick={() => onchoose?.(true)}>
						<FolderIcon data-icon="inline-start" />{m.import_choose_folder()}
					</Button>
				</div>
			</div>
			<form
				class="grid gap-2"
				onsubmit={(event) => {
					event.preventDefault();
					onpaste?.(text);
					text = '';
				}}
			>
				<label for="import-text" class="font-medium">{m.import_or_paste()}</label>
				<Textarea
					id="import-text"
					dir="ltr"
					class="max-h-72 resize-none"
					placeholder={m.import_paste_example()}
					spellcheck={false}
					bind:value={text}
				/>
				<Button type="submit" variant="outline" class="justify-self-end" disabled={text.trim() === ''}>
					{m.import_use_text()}
				</Button>
			</form>
		{:else if current.kind === 'counting'}
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>{m.common_cancel()}</Button>
			</Dialog.Footer>
		{:else if current.kind === 'ready'}
			<p class="text-xl font-semibold tabular-nums" role="status">
				{current.offer.games === 0 ? m.import_no_games() : games(current.offer.games)}
			</p>
			{#if current.offer.regulars.length > 0}
				<fieldset>
					<legend class="font-medium">{m.import_which_is_you()}</legend>
					{#each current.offer.regulars as { name, games: played } (name)}
						<label class="flex min-h-7 items-center gap-2 pointer-coarse:mt-2 pointer-coarse:min-h-12">
							<Checkbox bind:checked={() => mine.includes(name), (checked) => onmark?.(name, checked)} />
							<span class="wrap-anywhere">{name}</span>
							<span class="ms-auto shrink-0 text-muted-foreground tabular-nums">{games(played)}</span>
						</label>
					{/each}
				</fieldset>
			{/if}
			{#if problems.length > 0}
				<p>{m.import_not_opened({ count: problems.length })}</p>
				{@render problemList()}
			{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>
					{current.offer.games === 0 ? m.import_choose_else() : m.import_back()}
				</Button>
				{#if current.offer.games > 0}
					<Button {@attach focus} onclick={onstart}>{m.import_start({ count: current.offer.games })}</Button>
				{/if}
			</Dialog.Footer>
		{:else if current.kind === 'importing'}
			<div class="grid gap-2">
				<Progress
					aria-label={m.import_games_read()}
					max={Math.max(current.offer.games, 1)}
					value={current.totals.read}
				/>
				<p class="text-muted-foreground tabular-nums">
					{m.import_read_of({ read: current.totals.read, count: current.offer.games })}
				</p>
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>{m.import_cancel()}</Button>
				<Button {@attach focus} onclick={onclose}>{m.import_continue()}</Button>
			</Dialog.Footer>
		{:else}
			{#if current.report.end.kind === 'failed'}
				<p class="text-destructive" role="alert">{current.report.end.reason}</p>
			{/if}
			{#if current.report.end.kind !== 'finished'}
				<p>{m.import_kept()}</p>
			{/if}
			{#if current.report.totals.variants > 0}
				<p>{m.import_variants({ app: APP_NAME, count: current.report.totals.variants })}</p>
			{/if}
			{#if problems.length > 0}
				<p>{m.import_not_read({ count: problemCount })}</p>
				{@render problemList()}
			{/if}
			<Dialog.Footer>
				{#if problems.length > 0}
					<Button variant="outline" onclick={copyReport}>{m.common_copy_report()}</Button>
				{/if}
				{#if onreviewall && isLarge(gamesAdded(current.report.totals))}
					<Button variant="outline" onclick={onreviewall}>{m.review_many_all()}</Button>
				{/if}
				{#if ongames && current.report.totals.stored > 0}
					<Button {@attach focus} onclick={ongames}>{m.import_see_games()}</Button>
				{:else}
					<Button {@attach focus} onclick={onclose}>{m.common_done()}</Button>
				{/if}
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
