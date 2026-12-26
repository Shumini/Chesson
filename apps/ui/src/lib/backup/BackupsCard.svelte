<!--
	@component
	The backups on the Settings screen (FR-DAT-03, FR-DAT-04): saving one now, and restoring one that Chesson made by
	itself or that the player saved.
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import { formatMoment } from '#lib/library/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Backup, BackupList } from './backups.svelte.ts';

	interface Props {
		/** `null` until they are read. */
		made: BackupList | null;
		error?: string | null;
		isSaving?: boolean;
		onsave: () => void;
		onchoose: () => void;
		/** Shows what is in one, before it is restored. */
		onlook: (backup: Backup) => void;
	}

	const KINDS = {
		daily: m.backup_daily,
		beforeRestore: m.backup_before_restore,
		beforeErase: m.backup_before_erase,
		beforeUpdate: m.backup_before_update
	};

	let { made, error = null, isSaving = false, onsave, onchoose, onlook }: Props = $props();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="text-xl"><h2>{m.backup_title()}</h2></Card.Title>
		<Card.Description>{m.backup_about({ app: APP_NAME })}</Card.Description>
	</Card.Header>
	<Card.Content>
		{#if made?.trouble}
			<p class="text-destructive" role="alert">{m.backup_not_made({ reason: made.trouble })}</p>
		{/if}
		{#if made?.backups.length === 0}
			<p class="text-muted-foreground">{m.backup_none({ app: APP_NAME })}</p>
		{:else if made}
			<ul class="divide-y rounded-sm border" aria-label={m.backup_list()}>
				{#each made.backups as backup (backup.name)}
					{@const { madeAt, games } = backup.contents}
					{@const date = madeAt === null ? backup.name : formatMoment(madeAt)}
					{@const count = m.common_games({ count: games })}
					<li class="flex flex-wrap items-center justify-end gap-2 px-3 py-2 compact:py-1">
						<div class="min-w-0 flex-1 basis-1/2 tabular-nums">
							<p class="font-medium wrap-anywhere">{date}</p>
							<p class="text-muted-foreground">
								{KINDS[backup.kind]({ games: count })}
							</p>
						</div>
						<Button
							variant="outline"
							size="xs"
							aria-label={m.backup_restore_from({ date })}
							disabled={isSaving}
							onclick={() => onlook(backup)}
						>
							{m.backup_restore()}
						</Button>
					</li>
				{/each}
			</ul>
		{/if}
		{#if error}
			<p class="text-destructive" role="alert">{error}</p>
		{/if}
		<div class="flex flex-wrap gap-2 pointer-coarse:gap-3">
			<Button disabled={isSaving} onclick={onsave}>
				{isSaving ? m.backup_saving() : m.backup_now()}
			</Button>
			<Button variant="outline" disabled={isSaving} onclick={onchoose}>{m.backup_choose()}</Button>
		</div>
	</Card.Content>
</Card.Root>
