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
	import { toast } from 'svelte-sonner';
	import type { ImportStateDto_Serialize as ImportState } from '#lib/bindings.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { formatNumber, games, place, reportText, summary } from './report.ts';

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
		onclose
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
				return 'Importing games';
			case 'done':
				return current.report.end.kind === 'finished' ? 'Import finished' : 'Import stopped';
			default:
				return 'Import games';
		}
	});
	const source = $derived.by(() => {
		if (current.kind !== 'ready' && current.kind !== 'importing') return '';
		const { names, fileCount } = current.offer;
		if (fileCount === 0) return 'Pasted text';
		const more = fileCount - names.length;
		return names.join(', ') + (more > 0 ? ` and ${formatNumber(more)} more` : '');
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
		try {
			await navigator.clipboard.writeText(reportText(current.report));
			toast.success('Report copied.');
		} catch {
			toast.error('Could not copy the report. Allow clipboard access and try again.');
		}
	}
</script>

{#snippet problemList()}
	{#if problems.length > 0}
		<ScrollArea class="flex max-h-72 flex-col rounded-sm border" viewportLabel="Problems">
			<ul class="grid gap-2 p-3">
				{#each problems.slice(0, MAX_SHOWN) as { where, reason }, i (i)}
					<li>
						<p class="font-medium wrap-anywhere">{where}</p>
						<p class="wrap-anywhere text-muted-foreground">{reason}</p>
					</li>
				{/each}
				{#if problemCount > MAX_SHOWN}
					<li class="text-muted-foreground">
						And {formatNumber(problemCount - MAX_SHOWN)} more.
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
					From your accounts, or from PGN files, which every chess program can export. You can also drop files
					or folders anywhere on the window.
				{:else if current.kind === 'counting'}
					Counting the games…
				{:else if current.kind === 'done'}
					{summary(current.report)}.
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
						<GlobeIcon data-icon="inline-start" />Chess.com or Lichess
					</Button>
					<Button variant="outline" onclick={() => onchoose?.(false)}>
						<FileIcon data-icon="inline-start" />Choose files
					</Button>
					<Button variant="outline" onclick={() => onchoose?.(true)}>
						<FolderIcon data-icon="inline-start" />Choose a folder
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
				<label for="import-text" class="font-medium">Or paste games</label>
				<Textarea
					id="import-text"
					class="max-h-72 resize-none"
					placeholder="1. e4 e5 2. Nf3 Nc6"
					spellcheck={false}
					bind:value={text}
				/>
				<Button type="submit" variant="outline" class="justify-self-end" disabled={text.trim() === ''}>
					Use this text
				</Button>
			</form>
		{:else if current.kind === 'counting'}
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>Cancel</Button>
			</Dialog.Footer>
		{:else if current.kind === 'ready'}
			<p class="text-xl font-semibold tabular-nums" role="status">
				{current.offer.games === 0 ? 'No games found' : games(current.offer.games)}
			</p>
			{#if current.offer.regulars.length > 0}
				<fieldset>
					<legend class="font-medium">Which of these is you?</legend>
					{#each current.offer.regulars as { name, games: played } (name)}
						<label class="flex min-h-7 items-center gap-2 pointer-coarse:mt-2 pointer-coarse:min-h-12">
							<Checkbox bind:checked={() => mine.includes(name), (checked) => onmark?.(name, checked)} />
							<span class="wrap-anywhere">{name}</span>
							<span class="ml-auto shrink-0 text-muted-foreground tabular-nums">{games(played)}</span>
						</label>
					{/each}
				</fieldset>
			{/if}
			{#if problems.length > 0}
				<p>{problems.length === 1 ? 'This' : 'These'} could not be opened:</p>
				{@render problemList()}
			{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>
					{current.offer.games === 0 ? 'Choose something else' : 'Back'}
				</Button>
				{#if current.offer.games > 0}
					<Button {@attach focus} onclick={onstart}>Import {games(current.offer.games)}</Button>
				{/if}
			</Dialog.Footer>
		{:else if current.kind === 'importing'}
			<div class="grid gap-2">
				<Progress
					aria-label="Games read"
					max={Math.max(current.offer.games, 1)}
					value={current.totals.read}
				/>
				<p class="text-muted-foreground tabular-nums">
					{formatNumber(current.totals.read)} of {games(current.offer.games)}
				</p>
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={oncancel}>Cancel import</Button>
				<Button {@attach focus} onclick={onclose}>Continue in the background</Button>
			</Dialog.Footer>
		{:else}
			{#if current.report.end.kind === 'failed'}
				<p class="text-destructive" role="alert">{current.report.end.reason}</p>
			{/if}
			{#if current.report.end.kind !== 'finished'}
				<p>The imported games are kept. Import the same files again to add the rest.</p>
			{/if}
			{#if current.report.totals.variants > 0}
				<p>
					{games(current.report.totals.variants)} of a chess variant
					{current.report.totals.variants === 1 ? 'was' : 'were'} skipped. Chesson reads standard chess.
				</p>
			{/if}
			{#if problems.length > 0}
				<p>
					{problemCount === 1 ? 'This' : `These ${formatNumber(problemCount)}`} could not be read:
				</p>
				{@render problemList()}
			{/if}
			<Dialog.Footer>
				{#if problems.length > 0}
					<Button variant="outline" onclick={copyReport}>Copy report</Button>
				{/if}
				<Button {@attach focus} onclick={onclose}>Done</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
