<!--
	@component
	Which review a game gets, or many games at once, and how long that takes on this computer (FR-REV-10, FR-REV-11).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import { joined } from '#lib/locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { duration, effortName, type Effort, type ReviewChoice } from './depth.ts';

	interface Props {
		open: boolean;
		title: string;
		about: string;
		/** Says that there is nothing to choose. */
		none: string;
		choices: readonly ReviewChoice[];
		/** Asks for the review. If that fails, the window stays open and says why. */
		onstart: (effort: Effort | null) => Promise<unknown>;
	}

	let { open = $bindable(), title, about, none, choices, onstart }: Props = $props();

	const uid = $props.id();
	const KINDS = [
		{ kind: 'quick', heading: null },
		{ kind: 'depth', heading: m.review_deeper_by_depth() },
		{ kind: 'seconds', heading: m.review_deeper_by_time() }
	] as const;

	const kindOf = (effort: Effort | null) => effort?.kind ?? 'quick';
	const keyOf = (effort: Effort | null) => `${kindOf(effort)}-${effort?.value ?? 0}`;

	/** What the player picked. Until then, it is the default. */
	let picked = $state<string | null>(null);
	const chosen = $derived(
		choices.find(({ effort, isDefault }) => (picked === null ? isDefault : keyOf(effort) === picked))
	);
	let isStarting = $state(false);
	let error = $state<string | null>(null);

	let opener: Element | null = null;
	$effect.pre(() => {
		if (open) opener = document.activeElement;
	});

	/** The button that opened the window may be gone, because the games are no longer chosen. The heading is still there. */
	function onCloseAutoFocus(event: Event) {
		if (opener?.isConnected && opener !== document.body) return;
		event.preventDefault();
		document.querySelector<HTMLElement>('main h1')?.focus();
	}

	function onOpenChangeComplete(open: boolean) {
		if (open) return;
		picked = null;
		error = null;
	}

	async function start(event: SubmitEvent) {
		event.preventDefault();
		if (!chosen || isStarting) return;
		isStarting = true;
		error = null;
		try {
			await onstart(chosen.effort);
			open = false;
		} catch (e) {
			error = messageOf(e);
		}
		isStarting = false;
	}
</script>

<Dialog.Root bind:open {onOpenChangeComplete}>
	<Dialog.Content class="sm:max-w-lg" {onCloseAutoFocus}>
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
			<Dialog.Description>{choices.length > 0 ? about : none}</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={start}>
			<RadioGroup.Root
				class="grid gap-4"
				aria-label={title}
				bind:value={() => (chosen ? keyOf(chosen.effort) : ''), (value) => (picked = value)}
			>
				{#each KINDS as { kind, heading } (kind)}
					{@const offered = choices.filter(({ effort }) => kindOf(effort) === kind)}
					{#if offered.length > 0}
						<div
							role={heading ? 'group' : 'presentation'}
							aria-labelledby={heading ? `${uid}-${kind}` : undefined}
							class="grid gap-1"
						>
							{#if heading}
								<h3 id="{uid}-{kind}" class="font-medium">{heading}</h3>
							{/if}
							{#each offered as { effort, games, seconds } (effort?.value)}
								{@const key = keyOf(effort)}
								{@const time = duration(seconds)}
								<label
									for="{uid}-{key}"
									class="flex min-h-8 items-center gap-2 rounded-sm px-2 py-1 hover:bg-muted pointer-coarse:min-h-12"
								>
									<RadioGroup.Item
										id="{uid}-{key}"
										value={key}
										aria-labelledby="{uid}-{key}-name"
										aria-describedby="{uid}-{key}-time"
									/>
									<!-- The time stands under the name where both don't fit side by side. -->
									<span class="flex min-w-0 flex-1 flex-wrap justify-between gap-x-4 tabular-nums">
										<span id="{uid}-{key}-name">{effort ? effortName(effort) : m.review_quick()}</span>
										<span id="{uid}-{key}-time" class="text-muted-foreground">
											{games === undefined ? time : joined([m.common_games({ count: games }), time])}
										</span>
									</span>
								</label>
							{/each}
						</div>
					{/if}
				{/each}
			</RadioGroup.Root>
			{#if error}
				<p class="wrap-anywhere text-destructive" role="alert">{error}</p>
			{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (open = false)}>{m.common_cancel()}</Button>
				<Button type="submit" disabled={!chosen || isStarting}>{m.review_deeper_start()}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
