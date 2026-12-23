<!-- The recap in front of a review (FR-REV-22), over the review of a real game from `reviewed-game.ts`. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { expect, screen, userEvent, waitFor, within } from 'storybook/test';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { Review } from '#lib/review/review.svelte.ts';
	import ReviewScreen from '#lib/review/ReviewScreen.svelte';
	import { animationsSettled } from './helpers.ts';
	import { mockAnalysis, type Mock } from './mock-analysis.ts';
	import { GAME, GAME_STUDY, REVIEW, reviewedTo, reviewedWith } from './reviewed-game.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Review/Recap',
		globals: desktop,
		parameters: {
			layout: 'fullscreen',
			viewport: {
				options: {
					desktop: { name: 'Desktop', styles: { width: '1184px', height: '772px' } },
					small: { name: 'Smallest window', styles: { width: '896px', height: '640px' } },
					phone: { name: 'Phone', styles: { width: '393px', height: '716px' } }
				}
			}
		}
	});

	const BRILLIANT = reviewedWith({ 20: 'great', 23: 'brilliant', 39: 'great' });
	const won = { ...GAME, result: '1-0' };
	const few = reviewedTo(18, { kind: 'done' });
	const SHORT = {
		...few,
		of: 18,
		white: { ...few.white, rating: null },
		black: { ...few.black, rating: null }
	};

	const given =
		(report: Mock['report'], game = won) =>
		() =>
			mockAnalysis({ opened: { game, study: GAME_STUDY }, report });

	const begun = () => {
		const review = new Review();
		void review.open(GAME);
		return review;
	};

	const recap = async (name: string) => {
		const dialog = await screen.findByRole('dialog', { name });
		await animationsSettled(document.body);
		return within(dialog);
	};

	const gone = async () => {
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await animationsSettled(document.body);
	};

	/** Both players in words, White first. */
	const players = (dialog: ReturnType<typeof within>) =>
		dialog.getAllByRole('group').map((card: HTMLElement) => card.textContent.replaceAll(/\s+/g, ' ').trim());
	/** The moves of each kind, as a screen reader says them. */
	const kinds = (dialog: ReturnType<typeof within>) =>
		within(dialog.getByRole('list', { name: 'Moves of each kind' }))
			.getAllByRole('listitem')
			.map((item) => item.querySelector('.sr-only')?.textContent.trim());
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<ActionCenter navigate={() => {}} />
		<ReviewScreen review={begun()} onanalyse={() => {}} />
	</div>
{/snippet}

<!-- Verifies: FR-REV-22, FR-REV-04, FR-ACC-06, UF-03 -->
<Story
	name="Brilliant"
	template={app}
	beforeEach={given(BRILLIANT)}
	play={async ({ canvasElement }) => {
		const dialog = await recap('You won');
		await expect(dialog.getByText('You played a brilliant move.')).toBeVisible();
		// The numbers count up first.
		await waitFor(() =>
			expect(players(dialog)).toEqual([
				'You 1540 Accuracy 80.3% Estimated Elo 1650',
				'Ben Okafor 1585 Accuracy 91.9% Estimated Elo 2800'
			])
		);
		await expect(kinds(dialog)).toEqual([
			'Brilliant: You 1, Ben Okafor 0',
			'Great: You 1, Ben Okafor 1',
			'Best: You 22, Ben Okafor 27',
			'Excellent: You 2, Ben Okafor 1',
			'Good: You 4, Ben Okafor 5',
			'Book: You 5, Ben Okafor 4',
			'Inaccuracy: You 1, Ben Okafor 0',
			'Mistake: You 3, Ben Okafor 2',
			'Blunder: You 1, Ben Okafor 0'
		]);
		// Enter goes on, and the keys of the board work from there.
		await expect(dialog.getByRole('button', { name: 'Review' })).toHaveFocus();
		await userEvent.keyboard('{Enter}');
		await gone();
		const canvas = within(canvasElement);
		await waitFor(() => expect(canvas.getByRole('heading', { level: 1 })).toHaveFocus());
		await userEvent.keyboard('{ArrowRight}');
		await expect(canvas.getByRole('slider')).toHaveAttribute('aria-valuenow', '1');
	}}
/>

<!-- Verifies: FR-REV-22 -->
<Story
	name="Lost"
	template={app}
	beforeEach={given(REVIEW, GAME)}
	play={async () => {
		const dialog = await recap('You lost');
		await expect(dialog.getByText('You played 23 best moves.')).toBeVisible();
		await expect(dialog.getByRole('link', { name: 'All games' })).toHaveAttribute('href', '/review');
	}}
/>

<!-- Verifies: FR-REV-22 -->
<Story
	name="Being reviewed"
	template={app}
	beforeEach={given(reviewedTo(30))}
	play={async ({ canvasElement }) => {
		const dialog = await recap('You won');
		await expect(dialog.getByText('Reviewing: 30 of 81 positions')).toBeVisible();
		await expect(players(dialog)[0]).toBe('You 1540 Accuracy – Estimated Elo –');
		await expect(kinds(dialog)[2]).toBe('Best: You 3, Ben Okafor 4');
		await expect(dialog.queryByText(/^You played/)).toBeNull();
		// Nobody has to wait for the engine.
		await userEvent.keyboard('{Escape}');
		await gone();
		await expect(within(canvasElement).getByRole('heading', { level: 1 })).toHaveFocus();
	}}
/>

<!-- Verifies: FR-REV-22, FR-REV-04 -->
<Story
	name="Too few moves"
	template={app}
	beforeEach={given(SHORT, { ...GAME, mySide: null, result: '1/2-1/2', whiteElo: null, playedOn: null })}
	play={async () => {
		const dialog = await recap('A draw');
		await waitFor(() =>
			expect(players(dialog)[0]).toBe('Ann Marlowe Accuracy 80.3% Estimated Elo Too few moves')
		);
		await expect(dialog.getByText('Ben Okafor played one best move.')).toBeVisible();
	}}
/>

<!-- Verifies: FR-REV-22 -->
<Story
	name="Stopped"
	template={app}
	beforeEach={given(
		reviewedTo(30, { kind: 'stopped', reason: 'The engine stopped by itself.', lastWords: [] }),
		{ ...GAME, mySide: null }
	)}
	play={async () => {
		const dialog = await recap('Ben Okafor won');
		await expect(dialog.getByText('The engine stopped, so this review is not complete.')).toBeVisible();
	}}
/>

<Story name="Small window" globals={small} template={app} beforeEach={given(BRILLIANT)} />

<!-- Everything is in view. -->
<Story
	name="Phone"
	globals={phone}
	template={app}
	beforeEach={given(BRILLIANT)}
	play={async () => {
		await recap('You won');
		const dialog = screen.getByRole('dialog');
		await expect(dialog.scrollHeight).toBeLessThanOrEqual(dialog.clientHeight);
	}}
/>
