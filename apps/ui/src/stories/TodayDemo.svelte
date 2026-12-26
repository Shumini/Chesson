<!-- Story fixture: Today and the screens of its tasks in the app's frame, as `routes/+layout.svelte` puts them together.
     It follows the links and `goto` itself. -->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { goto } from '$app/navigation';
	import { mocked } from 'storybook/test';
	import AppShell from '#lib/shell/AppShell.svelte';
	import FocusStrip from '#lib/today/FocusStrip.svelte';
	import { finish, taskAt } from '#lib/today/open.ts';
	import { today } from '#lib/today/today.svelte.ts';
	import TodayPage from '../routes/+page.svelte';
	import ReviewPage from '../routes/review/+page.svelte';
	import TrainPage from '../routes/train/+page.svelte';

	let path = $state('/');
	const task = $derived(taskAt(path));

	mocked(goto).mockImplementation((href) => {
		path = String(href);
		return Promise.resolve();
	});

	const followsLinks: Attachment<HTMLElement> = (element) => {
		const follow = (event: MouseEvent) => {
			const href = (event.target as Element).closest('a')?.getAttribute('href');
			if (!href) return;
			event.preventDefault();
			path = href;
		};
		element.addEventListener('click', follow);
		return () => element.removeEventListener('click', follow);
	};
</script>

{#snippet strip()}
	{#if task}
		<FocusStrip {task} error={today.error} onfinish={() => void finish()} onexit={() => (path = '/')} />
	{/if}
{/snippet}

<div class="h-screen bg-background" {@attach followsLinks}>
	<AppShell {path} strip={task ? strip : undefined}>
		{#if path === '/train'}
			<TrainPage />
		{:else if path === '/review'}
			<ReviewPage />
		{:else}
			<TodayPage />
		{/if}
	</AppShell>
</div>
