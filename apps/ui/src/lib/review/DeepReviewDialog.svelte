<!--
	@component
	How deep the engine analyzes a game again, and how long that takes on this computer (FR-REV-10).
-->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { messageOf } from '#lib/errors.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { duration, effortName, type DeepChoice, type Effort } from './depth.ts';

	interface Props {
		open: boolean;
		choices: readonly DeepChoice[];
		/** Asks for the review. If that fails, the window stays open and says why. */
		onstart: (effort: Effort) => Promise<unknown>;
	}

	let { open = $bindable(), choices, onstart }: Props = $props();

	const uid = $props.id();
	const KINDS = [
		{ kind: 'depth', title: m.review_deeper_by_depth() },
		{ kind: 'seconds', title: m.review_deeper_by_time() }
	] as const;

	const keyOf = ({ kind, value }: Effort) => `${kind}-${value}`;

	/** What the player picked. Until then, it is the default. */
	let picked = $state<string | null>(null);
	const chosen = $derived(
		choices.find(({ effort, isDefault }) => (picked === null ? isDefault : keyOf(effort) === picked))
	);
	let isStarting = $state(false);
	let error = $state<string | null>(null);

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
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.review_deeper_title()}</Dialog.Title>
			<Dialog.Description>
				{choices.length > 0 ? m.review_deeper_about() : m.review_deeper_none()}
			</Dialog.Description>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={start}>
			<RadioGroup.Root
				class="grid gap-4"
				aria-label={m.review_deeper_title()}
				bind:value={() => (chosen ? keyOf(chosen.effort) : ''), (value) => (picked = value)}
			>
				{#each KINDS as { kind, title } (kind)}
					{@const offered = choices.filter(({ effort }) => effort.kind === kind)}
					{#if offered.length > 0}
						<div role="group" aria-labelledby="{uid}-{kind}" class="grid gap-1">
							<h3 id="{uid}-{kind}" class="font-medium">{title}</h3>
							{#each offered as { effort, seconds } (effort.value)}
								{@const key = keyOf(effort)}
								<label
									for="{uid}-{key}"
									class="flex min-h-8 items-center gap-2 rounded-sm px-2 hover:bg-muted pointer-coarse:min-h-12"
								>
									<RadioGroup.Item
										id="{uid}-{key}"
										value={key}
										aria-labelledby="{uid}-{key}-name"
										aria-describedby="{uid}-{key}-time"
									/>
									<span id="{uid}-{key}-name" class="tabular-nums">{effortName(effort)}</span>
									<span id="{uid}-{key}-time" class="ms-auto text-end text-muted-foreground tabular-nums">
										{duration(seconds)}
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
