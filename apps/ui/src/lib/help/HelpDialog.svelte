<!--
	@component
	The help (NFR-USE-08): a page for each screen, how moves are judged in plain words, and what the app sends to whom
	(NFR-PRIV-03).
-->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { APP_NAME } from '#lib/app-name.ts';
	import { shortcuts } from '#lib/actions/shortcuts.svelte.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import type { Host } from '#lib/network/network.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { LABELS, type Label } from '#lib/review/labels.ts';
	import Seal from '#lib/review/Seal.svelte';
	import { topics, type TopicId } from './topics.ts';

	interface Props {
		/** The page to show. `null` closes the window. */
		topic: TopicId | null;
		/** Every host that the app can contact. */
		hosts: readonly Host[];
		ontopic: (topic: TopicId) => void;
		onreport: () => void;
		onclose: () => void;
	}

	let { topic, hosts, ontopic, onreport, onclose }: Props = $props();

	/** What a move of each kind is, in the words of `docs/spec/scoring.md` for players. */
	const kinds: readonly (readonly [Label, string])[] = [
		['brilliant', m.help_moves_brilliant()],
		['great', m.help_moves_great()],
		['best', m.help_moves_best()],
		['excellent', m.help_moves_less({ percent: 2 })],
		['good', m.help_moves_less({ percent: 5 })],
		['book', m.help_moves_book()],
		['inaccuracy', m.help_moves_less({ percent: 10 })],
		['mistake', m.help_moves_mistake({ percent: 10 })],
		['miss', m.help_moves_miss()],
		['blunder', m.help_moves_blunder({ percent: 20 })]
	];
	const sent: Record<Host['purpose'], string> = {
		games: m.privacy_games(),
		releases: m.privacy_releases(),
		files: m.privacy_files()
	};

	/** Stays while the window fades out. */
	let shown = $state.raw<TopicId>(untrack(() => topic ?? 'today'));
	$effect.pre(() => {
		if (topic) shown = topic;
	});
	const page = $derived(topics.find(({ id }) => id === shown)!);
	const keys = $derived(shortcuts.keys('show-shortcuts')?.join(' + '));

	let heading = $state<HTMLElement>();

	async function go(id: TopicId) {
		ontopic(id);
		await tick();
		// A screen reader reads on from here, and the page begins at its top.
		heading?.focus();
	}
</script>

<Dialog.Root bind:open={() => topic !== null, (value) => !value && onclose()}>
	<!-- It is as high as it can be, so that it stays where it is from page to page. -->
	<Dialog.Content
		class="h-full content-start sm:max-w-3xl"
		onOpenAutoFocus={(event) => {
			event.preventDefault();
			heading?.focus();
		}}
	>
		<Dialog.Header>
			<Dialog.Title>{m.help_title()}</Dialog.Title>
		</Dialog.Header>
		<div class="flex flex-col gap-6 sm:flex-row">
			<article class="grid min-w-0 flex-1 content-start gap-3">
				<h3 bind:this={heading} tabindex="-1" class="text-xl font-semibold outline-none">{page.title}</h3>
				{#if page.id === 'moves'}
					<p>{m.help_moves_chance({ app: APP_NAME })}</p>
					<p>{m.help_moves_kinds()}</p>
					<dl class="grid gap-2">
						{#each kinds as [kind, words] (kind)}
							<div>
								<dt class="flex items-center gap-1 font-medium"><Seal {kind} />{LABELS[kind]}</dt>
								<dd class="ps-6 text-muted-foreground">{words}</dd>
							</div>
						{/each}
					</dl>
				{:else if page.id === 'privacy'}
					<p>{m.privacy_local({ app: APP_NAME })}</p>
					<p>{m.privacy_sites({ app: APP_NAME })}</p>
					<dl class="divide-y rounded-sm border">
						{#each hosts as { host, name, purpose } (host)}
							<div class="px-3 py-2">
								<dt class="wrap-anywhere">
									<span class="font-medium">{name}</span>
									<span dir="ltr" class="text-muted-foreground">{host}</span>
								</dt>
								<dd class="text-muted-foreground">{sent[purpose]}</dd>
							</div>
						{/each}
					</dl>
				{/if}
				{#each page.paragraphs as paragraph (paragraph)}
					<p>{paragraph}</p>
				{/each}
				{#if page.id === 'settings' && keys}
					<p>{m.help_settings_keys({ key: keys })}</p>
				{/if}
				{#if page.id === 'review'}
					<Button variant="outline" class="justify-self-start" onclick={() => go('moves')}>
						{m.help_moves()}
					</Button>
				{/if}
			</article>
			<nav aria-label={m.help_topics()} class="grid shrink-0 content-start gap-1">
				{#each topics as { id, title } (id)}
					<Button
						variant={id === page.id ? 'secondary' : 'ghost'}
						class="justify-start"
						aria-current={id === page.id ? 'page' : undefined}
						onclick={() => go(id)}
					>
						{title}
					</Button>
				{/each}
				<Button variant="outline" class="mt-3" onclick={onreport}>{m.report_title()}</Button>
			</nav>
		</div>
	</Dialog.Content>
</Dialog.Root>
