<!--
	@component
	Asks which review many games get, from every screen (UF-11). Sits once in the root layout.
-->
<script lang="ts">
	import { APP_NAME } from '#lib/app-name.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { manyReviews } from './many.svelte.ts';
	import ReviewDialog from './ReviewDialog.svelte';
</script>

<ReviewDialog
	bind:open={manyReviews.open}
	title={m.review_many_title()}
	about={m.review_many_about({ app: APP_NAME })}
	none={m.review_many_none()}
	choices={manyReviews.choices}
	onstart={manyReviews.start}
/>
