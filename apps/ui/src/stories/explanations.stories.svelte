<!-- What the review says about a mistake (FR-REV-07), as wide as the panel beside the board. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect } from 'storybook/test';
	import type { GainDto_Serialize as Gain, PlacedDto, TacticDto } from '#lib/bindings.ts';
	import Sentence from '#lib/chess/Sentence.svelte';
	import { inSentence } from '#lib/chess/sentence.ts';
	import { explain, inShort, type Explanation, type Situation } from '#lib/review/explain.ts';

	const { Story } = defineMeta({ title: 'Review/Explanations' });

	type Example = [Explanation, Partial<Situation>?];

	const KNIGHT: Gain = { kind: 'piece', role: 'n', square: null };
	const on = (role: PlacedDto['role'], square: string): PlacedDto => ({ role, square });
	const tactic = (motif: TacticDto['motif'], by: PlacedDto, ...targets: PlacedDto[]): TacticDto => ({
		motif,
		by,
		targets,
		isNew: true
	});

	const TACTICS: Example[] = [
		[
			{
				kind: 'allows',
				tactic: tactic('fork', on('n', 'e7'), on('k', 'g8'), on('r', 'c8')),
				gain: { kind: 'piece', role: 'r', square: null }
			},
			{ answer: 'Ne7+' }
		],
		[
			{ kind: 'misses', tactic: tactic('pin', on('b', 'b5'), on('n', 'c6'), on('k', 'e8')), gain: KNIGHT },
			{ best: 'Bb5' }
		],
		[
			{
				kind: 'allows',
				tactic: { ...tactic('pin', on('b', 'b5'), on('n', 'c6'), on('k', 'e8')), isNew: false },
				gain: KNIGHT
			},
			{ answer: 'd5' }
		],
		[
			{
				kind: 'misses',
				tactic: tactic('skewer', on('r', 'd1'), on('k', 'd5'), on('q', 'd8')),
				gain: { kind: 'trade', pieces: 'queenForRook' }
			},
			{ best: 'O-O-O+' }
		],
		[
			{
				kind: 'allows',
				tactic: tactic('discoveredAttack', on('b', 'e6'), on('q', 'c4')),
				gain: { kind: 'material' }
			},
			{ answer: 'Nxe3' }
		],
		[
			{
				kind: 'misses',
				tactic: tactic('mateThreat', on('q', 'h5'), on('k', 'g8')),
				gain: { kind: 'pawns', count: 2 }
			},
			{ best: 'Qh5' }
		],
		[
			{ kind: 'allows', tactic: tactic('hangingPiece', on('b', 'g4'), on('n', 'g4')), gain: KNIGHT },
			{ answer: 'Bxg4' }
		]
	];

	const OTHERS: Example[] = [
		[{ kind: 'allowsMate', moves: 3, wasThreatened: false }, { answer: 'Qh7+' }],
		[{ kind: 'allowsMate', moves: 1, wasThreatened: true }, { answer: 'Qh7#' }],
		[{ kind: 'missesMate', moves: 1 }, { best: 'Rd8#' }],
		[{ kind: 'stalemates' }, { answer: null }],
		[{ kind: 'allows', tactic: null, gain: { kind: 'piece', role: 'n', square: 'h4' } }, { answer: 'Ne4' }],
		[{ kind: 'allows', tactic: null, gain: { kind: 'promotion' } }, { answer: 'h8=Q' }],
		[{ kind: 'misses', tactic: null, gain: { kind: 'back' } }, { best: 'Bxc4' }],
		[
			{ kind: 'weakens', swing: 'noLongerWinning' },
			{ before: 91, after: 62 }
		],
		[{ kind: 'weakens', swing: 'nowLosing' }, { after: 12 }],
		[{ kind: 'weakens', swing: 'worse' }]
	];

	const situation: Situation = { best: 'Nf3', answer: 'Rxd4', before: 71, after: 54 };
</script>

{#snippet list({ examples }: { examples: Example[] })}
	<ul class="grid max-w-xs gap-4 p-4 text-sm">
		{#each examples as [explanation, given], i (i)}
			<li>
				<p class="text-muted-foreground">{inShort(explanation)}</p>
				<p><Sentence text={explain(explanation, { ...situation, ...given }, inSentence)} /></p>
			</li>
		{/each}
	</ul>
{/snippet}

<!-- Verifies: FR-REV-07, FR-UI-04 -->
<Story
	name="Tactics"
	args={{ examples: TACTICS }}
	template={list}
	play={async ({ canvas, canvasElement }) => {
		await expect(canvas.getByText(/which forks/)).toHaveTextContent(
			'Allows Ne7+, which forks the king and the rook and wins the rook.'
		);
		// A move is one word that reads from left to right, with the picture of its piece.
		const [move] = canvasElement.querySelectorAll('bdi');
		await expect(move).toHaveAttribute('dir', 'ltr');
		await expect(move!.querySelectorAll('[data-slot=figurine]')).toHaveLength(1);
	}}
/>
<Story name="Without a tactic" args={{ examples: OTHERS }} template={list} />
