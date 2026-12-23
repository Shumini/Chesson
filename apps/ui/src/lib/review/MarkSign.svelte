<!--
	@component
	The sign of a move, such as `??`, in the colour of its kind. A pointer over it and a screen reader get the word.
-->
<script lang="ts">
	import { MARK_INKS, type Mark } from './labels.ts';

	interface Props {
		mark: Mark;
		/** In the colour of the text around it, where the ground has a colour of its own. */
		isPlain?: boolean;
	}

	let { mark, isPlain = false }: Props = $props();
</script>

<span class={['font-bold', !isPlain && MARK_INKS[mark.label]]} title={mark.name}>
	<span aria-hidden="true">{mark.sign}</span><span class="sr-only">&nbsp;{mark.name}</span>
</span>
