<!--
	@component
	A date that may stay empty. While it is, it says so: WebKit on Linux fills an empty date field with today's date
	in grey, which reads like a choice.
-->
<script lang="ts">
	import { Input } from '#lib/components/ui/input/index.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		label: string;
		/** `2026-01-31`, or nothing. */
		value: string;
		min?: string;
		max?: string;
	}

	let { label, value = $bindable(), min, max }: Props = $props();

	const id = $props.id();
	let field = $state<HTMLInputElement | null>(null);
	let hasFocus = $state(false);
	/** Only a part of the date was typed. It stays visible, or saving would complain about nothing. */
	let isHalfFilled = $state(false);
	const saysEmpty = $derived(value === '' && !hasFocus && !isHalfFilled);

	function leave() {
		hasFocus = false;
		isHalfFilled = field?.validity.badInput ?? false;
	}
</script>

<div class="grid gap-1">
	<label for={id}>{label}</label>
	<div class="relative" data-empty={saysEmpty || undefined} data-unset={value === '' || undefined}>
		<Input
			{id}
			type="date"
			min={min || undefined}
			max={max || undefined}
			bind:ref={field}
			bind:value
			onfocus={() => (hasFocus = true)}
			onblur={leave}
		/>
		{#if saysEmpty}
			<span
				class="pointer-events-none absolute inset-y-0 start-3 grid items-center text-muted-foreground"
				aria-hidden="true"
			>
				{m.accounts_any_date()}
			</span>
		{/if}
	</div>
</div>

<style>
	/* What the field suggests, or a part of a date, isn't a choice yet. */
	[data-unset] :global(input::-webkit-datetime-edit) {
		color: var(--muted-foreground);
	}

	[data-empty] :global(input::-webkit-datetime-edit) {
		visibility: hidden;
	}
</style>
