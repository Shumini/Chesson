<!-- The review of a game (UF-03): a real game from `reviewed-game.ts`. `mock-analysis.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
	import { tick } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import type { ReviewDto_Serialize as Report } from '#lib/bindings.ts';
	import type { Job } from '#lib/jobs/format.ts';
	import { jobs } from '#lib/jobs/jobs.svelte.ts';
	import { remembered } from '#lib/layout/remembered.svelte.ts';
	import { Review } from '#lib/review/review.svelte.ts';
	import ReviewScreen from '#lib/review/ReviewScreen.svelte';
	import ReviewPage from '../routes/review/+page.svelte';
	import { animationsSettled } from './helpers.ts';
	import { asked, LINES, mockAnalysis, type Mock } from './mock-analysis.ts';
	import { GAME, GAME_STUDY, REVIEW, reviewedTo } from './reviewed-game.ts';
	import { EMPTY } from './studies.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Review/Screen',
		parameters: {
			layout: 'fullscreen',
			// The room beside the sidebar or the rail, and above the bar of a phone.
			viewport: {
				options: {
					desktop: { name: 'Desktop', styles: { width: '1184px', height: '772px' } },
					small: { name: 'Smallest window', styles: { width: '896px', height: '640px' } },
					phone: { name: 'Phone', styles: { width: '393px', height: '716px' } }
				}
			}
		}
	});

	const opened = { game: GAME, study: GAME_STUDY };
	const onanalyse = fn();

	let review = $state.raw(new Review());

	/** The review of the game, once the player went on from the recap in front of it (stories of Review/Recap). */
	const given =
		(mock: Mock = { opened, report: REVIEW }) =>
		async () => {
			// Messages belong to the page, not to a story.
			toast.dismiss();
			jobs.all = [];
			onanalyse.mockClear();
			const cleanUp = mockAnalysis(mock);
			review = new Review();
			await review.open(GAME);
			review.isRecapOpen = false;
			return cleanUp;
		};

	const seen = (text: string | RegExp) =>
		waitFor(() =>
			expect(screen.getByText(text, { selector: '[data-title], [data-description]' })).toBeVisible()
		);

	/** For the check of the sizes, which a message can hide. */
	const withoutMessages = async () => {
		toast.dismiss();
		await waitFor(() => expect(document.querySelector('[data-sonner-toast]')).toBeNull());
	};

	/** The background reviews the game, so far. */
	const deeper = (percent: number, state: Job['state'] = { kind: 'running' }): Job => ({
		id: 1,
		work: { kind: 'review', done: 0, of: 1, now: { game: GAME.id, pass: 'deep', percent } },
		state,
		progress: { done: percent, of: 100 },
		secondsLeft: null
	});
	const DEEP: Report = { ...REVIEW, pass: 'deep', deep: { kind: 'depth', value: 22 } };

	const callsOf = (command: string) =>
		asked.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

	const arrows = (root: HTMLElement) =>
		[...root.querySelectorAll('[data-slot=board-arrow]')].map((arrow) => arrow.getAttribute('data-move'));

	const circles = (root: HTMLElement) => root.querySelectorAll('[data-slot=board-circle]').length;

	const sealsIn = (root: Element) =>
		[...root.querySelectorAll('[data-slot=seal]')].map((seal) => seal.getAttribute('data-kind'));

	const TRIED = GAME_STUDY.moves.length;
	/** Another 11th move of White, after the game's 11. e3, which stays the first. */
	const withTried = (san: string, uci: string, board: string) => ({
		...GAME_STUDY,
		canUndo: true,
		moves: [
			...GAME_STUDY.moves.map((move) =>
				move.id === 20 ? { ...move, children: [...move.children, TRIED] } : move
			),
			{
				...GAME_STUDY.moves[20]!,
				id: TRIED,
				parent: 20,
				children: [],
				san,
				uci,
				fen: `${board} b Kkq - 4 11`
			}
		]
	});
	const withQa4 = withTried('Qa4', 'c4a4', 'r3k2r/pppqp1bp/2n1bpp1/3n4/Q2P3P/2N2N2/PP2PPP1/2BRKB1R');
	/** What the engine would have played. */
	const withQb5 = withTried('Qb5', 'c4b5', 'r3k2r/pppqp1bp/2n1bpp1/1Q1n4/3P3P/2N2N2/PP2PPP1/2BRKB1R');

	/** 6... dxc4!? and 11. e3?? in the PGN of the game. */
	const withSigns = {
		...GAME_STUDY,
		moves: GAME_STUDY.moves.map((move) => ({
			...move,
			glyphs: { 12: [5], 21: [4] }[move.id] ?? []
		}))
	};
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<Toaster duration={Number.POSITIVE_INFINITY} />
		<ActionCenter navigate={() => {}} />
		<ReviewScreen {review} {onanalyse} />
	</div>
{/snippet}

<!-- Verifies: FR-REV-04, FR-REV-05, FR-REV-06, FR-REV-13, FR-UI-03 -->
<Story
	name="Reviewed"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('slider');
		await expect(canvas.getByRole('heading', { name: 'Ann Marlowe – Ben Okafor' })).toBeVisible();
		await userEvent.click(canvas.getByRole('tab', { name: 'Summary' }));
		await expect(canvas.getByText('80.3%')).toBeVisible();
		await expect(canvas.getByText('1650')).toBeVisible();
		await expect(canvas.getByText('D90 Grünfeld Defense: Flohr Variation')).toBeInTheDocument();
		const table = canvas.getByRole('table', { name: 'Moves by quality' });
		await expect(within(table).getByRole('row', { name: /^Blunder/ })).toHaveTextContent(/1\s*0$/);

		// A critical moment: the board, the mark, the arrows and what was better.
		const moments = within(canvas.getByRole('region', { name: 'Critical moments' })).getAllByRole('button');
		await expect(moments).toHaveLength(3);
		await userEvent.click(moments[0]!);
		await expect(moments[0]).toHaveAttribute('aria-current', 'step');
		await expect(sealsIn(canvasElement.querySelector('[data-slot=board-mark]')!)).toEqual(['blunder']);
		// The answer to it, the queen that this attacks, and what was better.
		await waitFor(() => expect(arrows(canvasElement)).toEqual(['d5e3', 'c4b5']));
		await expect(circles(canvasElement)).toBe(1);
		await expect(canvas.getByText(/^Better was/)).toHaveTextContent(
			'Better was Qb5. Allows Nxe3, a discovered attack'
		);
		await expect(canvas.getByRole('meter', { name: 'Evaluation' })).toHaveAttribute(
			'aria-valuetext',
			'-4.05'
		);

		// The graph has a mark for each lapse, bigger for a worse one, and a press goes to the move.
		const graph = canvas.getByRole('slider', { name: 'Who was better' });
		const sizes = (label: string) =>
			[...graph.querySelectorAll<HTMLElement>(`[data-label=${label}]`)].map(({ offsetWidth }) => offsetWidth);
		await expect([sizes('inaccuracy'), sizes('mistake'), sizes('blunder')]).toEqual([
			[6, 6, 6, 6],
			[8, 8],
			[11]
		]);
		await expect(graph).toHaveAttribute('aria-valuetext', '11. e3, Blunder: evaluation -4.05');
		const { left, top, width } = graph.getBoundingClientRect();
		const at = (ply: number) => ({ clientX: left + (width * ply) / 80, clientY: top + 8 });
		await userEvent.pointer([{ target: graph, coords: at(25) }]);
		await expect(await within(graph).findByText('13. a3')).toBeInTheDocument();
		await userEvent.pointer([{ target: graph, coords: at(25), keys: '[MouseLeft]' }]);
		await expect(graph).toHaveAttribute('aria-valuenow', '25');
		await userEvent.keyboard('{PageDown}');
		await expect(graph).toHaveAttribute('aria-valuenow', '15');

		// The move that left the opening theory.
		await userEvent.click(canvas.getByRole('button', { name: '5... Nc6' }));
		await expect(graph).toHaveAttribute('aria-valuenow', '10');
	}}
/>

<!-- Verifies: FR-REV-07, UF-03 -->
<Story
	name="Mistakes in words"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('slider');
		await userEvent.click(canvas.getByRole('tab', { name: 'Summary' }));
		const moments = within(canvas.getByRole('region', { name: 'Critical moments' })).getAllByRole('button');
		await expect(moments.map((moment) => moment.lastElementChild!.textContent.trim())).toEqual([
			'Allows a discovered attack',
			'Could have won back material',
			'Could have won back material'
		]);
		const explanation = canvasElement.querySelector('[data-slot=explanation]')!;
		const graph = canvas.getByRole('slider');
		await expect(explanation).toHaveTextContent('');
		const { height } = explanation.getBoundingClientRect();
		const sentences = [
			'Better was Qb5. Allows Nxe3, a discovered attack on the queen by the bishop on e6 that wins material.',
			'Misses Bxc4, which wins back the lost material.',
			'Misses Nxc3, which wins back the lost material.'
		];
		for (const [i, sentence] of sentences.entries()) {
			await userEvent.click(moments[i]!);
			await expect(explanation).toHaveTextContent(sentence);
			// What is below it stays where it is.
			await expect(explanation.getBoundingClientRect().height).toBe(height);
		}
		// The reason names the better move itself.
		await expect(explanation).not.toHaveTextContent('Better was');
		// Where no piece is lost, plain words say what changed, and no percentage.
		await userEvent.keyboard('{ArrowLeft}');
		await expect(graph).toHaveAttribute('aria-valuetext', '9. Qxc4, Inaccuracy: evaluation -1.51');
		await expect(explanation).toHaveTextContent(
			'The game was about equal, and now the other side is better. The best answer is Nxc3.'
		);
	}}
/>

<!-- Without a pointer, from the first move to a critical moment. Verifies: FR-REV-19, FR-ACC-03 -->
<Story
	name="Keyboard only"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const graph = await canvas.findByRole('slider');
		const spoken = (text: string) =>
			waitFor(() => expect(canvas.getByText(text, { selector: '[role=status]' })).toBeInTheDocument());
		await waitFor(() => expect(canvas.getByRole('heading', { level: 1 })).toHaveFocus());
		await userEvent.keyboard('{ArrowRight}');
		await spoken('White: d4. Book. Evaluation +0.19.');
		await userEvent.keyboard('n{ArrowLeft}{ArrowLeft}');
		await spoken(
			'Black: f6. Inaccuracy, best was h6. Gives the advantage away: the game is about equal now. The best answer is bishop to c1. Evaluation -0.24.'
		);
		await userEvent.keyboard('{End}');
		await expect(graph).toHaveAttribute('aria-valuenow', '80');
		await userEvent.keyboard('{ArrowLeft}{Home}');
		await expect(graph).toHaveAttribute('aria-valuenow', '0');
		await expect(canvas.getByRole('button', { name: 'Previous move' })).toBeDisabled();
		await userEvent.click(canvas.getByRole('tab', { name: 'Summary' }));
		const [moment] = within(canvas.getByRole('region', { name: 'Critical moments' })).getAllByRole('button');
		moment!.focus();
		await userEvent.keyboard('{Enter}');
		await expect(graph).toHaveAttribute('aria-valuenow', '21');
		// The keys go on from there, wherever the focus is.
		await userEvent.keyboard('{ArrowRight}');
		await expect(graph).toHaveAttribute('aria-valuenow', '22');
	}}
/>

<!-- Verifies: FR-REV-02, FR-UI-03, FR-UI-04 -->
<Story
	name="Moves"
	globals={desktop}
	template={app}
	beforeEach={given({ opened: { ...opened, study: withSigns }, report: REVIEW })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const list = within(await canvas.findByRole('list', { name: 'Moves' }));
		await expect(list.getByRole('button', { name: /^e3\s*Blunder$/ })).toBeVisible();
		// Every move of the game has a seal, also the good ones and those of known openings.
		const moves = canvasElement.querySelectorAll('[data-move]');
		await expect(moves).toHaveLength(80);
		const seals = [...moves].map((move) => sealsIn(move)[0]);
		await expect(seals.slice(0, 12)).toEqual([...Array(9).fill('book'), 'excellent', 'good', 'good']);
		await expect(seals).not.toContain(undefined);
		await expect(list.getByRole('button', { name: 'd4 Book' })).toBeVisible();
		// A sign in the PGN that says something else than the seal stays.
		await expect(list.getByRole('button', { name: /^dxc4\s*Good\s*interesting move$/ })).toHaveTextContent(
			'!?'
		);
		await userEvent.click(list.getByRole('button', { name: /^Qxc4\s*Inaccuracy$/ }));
		const lines = within(canvas.getByRole('list', { name: 'Best line' })).getAllByRole('listitem');
		await expect(lines).toHaveLength(1);
		await expect(callsOf('start_analysis')).toEqual([]);
	}}
/>

<!-- Verifies: FR-REV-09 -->
<Story
	name="Own line"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened,
		report: REVIEW,
		dests: [{ uci: 'c4a4', san: 'Qa4', from: 'c4', to: 'a4', promotion: null }],
		change: () => ({ kind: 'changed', study: withQa4, at: TRIED, hasCutLines: false })
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const graph = await canvas.findByRole('slider');
		await userEvent.keyboard('nn{ArrowLeft}');
		await expect(graph).toHaveAttribute('aria-valuenow', '20');
		canvas.getByRole('gridcell', { name: /^c4/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowLeft}{ArrowLeft}{Enter}');
		await expect(await canvas.findByText('Your own line.')).toBeVisible();
		await expect(callsOf('change_study')).toEqual([
			expect.objectContaining({ board: 'review', at: 20, change: { kind: 'play', uciOrSan: 'c4a4' } })
		]);
		// The live engine thinks about it, and the graph stays where the player left the game.
		await waitFor(() => expect(callsOf('start_analysis')).toHaveLength(1));
		await expect(graph).toHaveAttribute('aria-valuenow', '20');
		await userEvent.click(canvas.getByRole('button', { name: 'Back to game' }));
		await expect(canvas.queryByText('Your own line.')).toBeNull();
		await expect(graph).toHaveAttribute('aria-valuenow', '20');
		await expect(canvas.getByRole('meter')).toHaveAttribute('aria-valuetext', '+0.01');
		await expect(canvas.getByRole('heading', { level: 1 })).toHaveFocus();
	}}
/>

<!-- One press from what was played to what was best, and back. Verifies: FR-REV-23, FR-ACC-03 -->
<Story
	name="Best move"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened,
		report: REVIEW,
		change: () => ({ kind: 'changed', study: withQb5, at: TRIED, hasCutLines: false })
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const graph = await canvas.findByRole('slider');
		const best = () => canvas.getByRole('button', { name: 'Best move' });
		// Before the first move there is nothing to be better than.
		await expect(best()).toBeDisabled();
		await userEvent.keyboard('nn');
		await expect(graph).toHaveAttribute('aria-valuenow', '21');
		await userEvent.click(best());
		await expect(await canvas.findByText(/^Instead of/)).toHaveTextContent('Instead of 11. e3.');
		await expect(callsOf('change_study')).toEqual([
			expect.objectContaining({ board: 'review', at: 20, change: { kind: 'play', uciOrSan: 'c4b5' } })
		]);
		await expect(sealsIn(canvasElement.querySelector('[data-slot=board-mark]')!)).toEqual(['best']);
		await waitFor(() =>
			expect(canvas.getByText('White: queen to b5. Best.', { selector: '[role=status]' })).toBeInTheDocument()
		);
		// Back to the move that it stands for, not to the one before.
		await userEvent.keyboard('b');
		await expect(graph).toHaveAttribute('aria-valuenow', '21');
		await expect(best()).toBeEnabled();
		// The answer of the other side was the best one.
		await userEvent.keyboard('{ArrowRight}');
		await expect(best()).toBeDisabled();
		// The best move stays in the list of the moves, with its seal.
		await expect(canvas.getByRole('button', { name: /^11\. Qb5\s*Best$/ })).toBeInTheDocument();
		await userEvent.click(canvas.getByRole('button', { name: /^e3\s*Blunder$/ }));
		await userEvent.keyboard('h');
		await expect(await canvas.findByText(/^Instead of/)).toBeVisible();
	}}
/>

<!-- Verifies: FR-REV-08 -->
<Story
	name="Threat"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened,
		report: REVIEW,
		news: { lines: [{ ...LINES[0]!, first: 'd8d5', sans: ['Qxd5'] }] }
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('slider');
		await userEvent.keyboard('n{ArrowLeft}{ArrowLeft}{ArrowLeft}x');
		await waitFor(() =>
			expect(callsOf('start_analysis').at(-1)).toMatchObject({ order: { isThreat: true, at: 15 } })
		);
		// The review knows already who is better, so the engine looks for nothing else.
		await expect(callsOf('start_analysis')).toHaveLength(1);
		const threat = canvas.getByRole('button', { name: 'Show the threat' });
		await expect(threat).toHaveAttribute('aria-pressed', 'true');
		await waitFor(() => expect(arrows(canvasElement)).toEqual(['d8d5']));
		await userEvent.click(threat);
		await waitFor(() => expect(arrows(canvasElement)).toEqual(['a4c4']));
	}}
/>

<!-- Verifies: FR-REV-24 -->
<Story
	name="Hidden arrows"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('slider');
		await userEvent.keyboard('nn');
		await waitFor(() => expect(arrows(canvasElement)).toEqual(['d5e3', 'c4b5']));
		const button = canvas.getByRole('button', { name: 'Arrows on the board' });
		await expect(button).toHaveAttribute('aria-pressed', 'true');
		await userEvent.click(button);
		await expect(button).toHaveAttribute('aria-pressed', 'false');
		await waitFor(() => expect(arrows(canvasElement)).toEqual([]));
		await expect(circles(canvasElement)).toBe(0);
		// The words stay, and the app remembers the choice.
		await expect(canvas.getByText(/^Better was/)).toBeVisible();
		await expect(remembered.engine).toMatchObject({ arrows: false });
		await userEvent.keyboard('a');
		await expect(button).toHaveAttribute('aria-pressed', 'true');
		await waitFor(() => expect(arrows(canvasElement)).toEqual(['d5e3', 'c4b5']));
	}}
/>

<!-- Verifies: FR-REV-01 -->
<Story
	name="Being reviewed"
	globals={small}
	template={app}
	beforeEach={given({ opened, report: reviewedTo(30) })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText('Reviewing: 30 of 81 positions')).toBeVisible();
		await expect(canvas.queryByText('80.3%')).toBeNull();
		// What is known can be looked at.
		await userEvent.keyboard('n');
		await expect(canvas.getByRole('slider')).toHaveAttribute('aria-valuenow', '18');
		await userEvent.keyboard('{End}');
		await expect(canvas.getByRole('slider')).toHaveAttribute(
			'aria-valuetext',
			'40... Qb7#: not reviewed yet'
		);
	}}
/>

<!-- Verifies: UF-03, NFR-REL-02 -->
<Story
	name="Stopped"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened,
		report: reviewedTo(30, {
			kind: 'stopped',
			reason: 'The engine stopped by itself, twice in a row.',
			lastWords: ['info string NNUE evaluation', 'Illegal instruction']
		})
	})}
	play={async ({ canvasElement }) => {
		const alert = await within(canvasElement).findByRole('alert');
		await expect(alert).toHaveTextContent('The engine stopped, so this review is not complete.');
		await userEvent.click(within(alert).getByText('What the engine wrote'));
		await expect(within(alert).getByText(/Illegal instruction/)).toBeVisible();
		await userEvent.click(within(alert).getByRole('button', { name: 'Try again' }));
		await waitFor(() => expect(callsOf('open_review')).toHaveLength(2));
	}}
/>

<Story
	name="No moves"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened: { game: { ...GAME, moves: 0, eco: null, opening: null }, study: EMPTY },
		report: {
			...reviewedTo(1, { kind: 'done' }),
			of: 1,
			leavesTheoryAt: null,
			white: { ...REVIEW.white, accuracy: null, rating: null, counts: [] },
			black: { ...REVIEW.black, accuracy: null, rating: null, counts: [] }
		}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText('This game has no moves to review.')).toBeVisible();
		await expect(canvas.queryByRole('slider')).toBeNull();
	}}
/>

<Story
	name="Not opened"
	globals={desktop}
	template={app}
	beforeEach={given({ notOpened: 'This game is no longer in the library.' })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText('This game is no longer in the library.')).toBeVisible();
		await expect(canvas.getByRole('link', { name: 'All games' })).toHaveAttribute('href', '/history');
	}}
/>

<!-- Verifies: FR-APP-06, FR-REV-25 -->
<Story
	name="No game reviewed yet"
	globals={desktop}
	beforeEach={() => {
		mockIPC(() => null);
		return clearMocks;
	}}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByRole('heading', { name: 'Review' })).toBeVisible();
		await expect(canvas.getByText(/^The game that you review will be here/)).toBeVisible();
		await expect(canvas.getByRole('link', { name: 'Choose a game' })).toHaveAttribute('href', '/history');
	}}
>
	<div class="h-screen bg-background"><ReviewPage /></div>
</Story>

<!-- Verifies: FR-REV-20, FR-ACC-04 -->
<Story
	name="Export"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('slider');
		await userEvent.keyboard('n');
		const choose = async (name: string) => {
			await userEvent.click(canvas.getByRole('button', { name: 'More actions' }));
			await userEvent.click(await screen.findByRole('menuitem', { name }));
			await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
			await animationsSettled(document.body);
		};
		await choose('Save board as SVG');
		await seen('Picture of the board saved.');
		const [svg] = callsOf('save_picture') as { kind: string; name: string; bytes: number[] }[];
		await expect(svg).toMatchObject({ kind: 'svg', name: 'Ann Marlowe - Ben Okafor, 9... Be6' });
		await expect(new TextDecoder().decode(new Uint8Array(svg!.bytes))).toMatch(/^<svg /);
		await withoutMessages();
		await choose('Save board as PNG');
		// Drawing 1200 × 1200 pixels takes its time on a busy computer.
		await waitFor(() => expect(callsOf('save_picture')).toHaveLength(2), { timeout: 10_000 });
		const png = callsOf('save_picture')[1] as { bytes: number[] };
		await expect(png.bytes.slice(0, 4)).toEqual([0x89, 0x50, 0x4e, 0x47]);
		await withoutMessages();

		await choose('Describe the position in words');
		const dialog = await screen.findByRole('dialog', { name: 'This position in words' });
		await animationsSettled(document.body);
		await expect(within(dialog).getByText(/^White: /)).toBeVisible();
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await animationsSettled(document.body);
		await choose('Open in Analyze');
		await expect(onanalyse).toHaveBeenCalledOnce();
	}}
/>

<!-- Verifies: FR-REV-10 -->
<Story
	name="Asking for a deeper review"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement, step }) => {
		const canvas = within(canvasElement);
		const shown = await canvas.findByRole('button', { name: 'Review shown: Quick review' });
		await step('The player chooses how deep', async () => {
			await userEvent.click(shown);
			await userEvent.click(await screen.findByRole('menuitem', { name: 'Analyze deeper…' }));
			const dialog = within(await screen.findByRole('dialog', { name: 'Analyze deeper' }));
			await expect(
				dialog.getByRole('radio', { name: 'Depth 22', description: 'about 2 minutes' })
			).toBeChecked();
			await userEvent.click(dialog.getByRole('radio', { name: '3 seconds per position' }));
			await userEvent.click(dialog.getByRole('button', { name: 'Start' }));
			await expect(callsOf('request_deep_review')).toEqual([
				{ id: GAME.id, effort: { kind: 'seconds', value: 3 } }
			]);
			await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		});
		await step('It waits, runs and can be cancelled', async () => {
			await expect(shown).toHaveTextContent('Deeper, waiting');
			jobs.all = [deeper(34, { kind: 'paused' })];
			await waitFor(() => expect(shown).toHaveTextContent('Deeper, paused'));
			jobs.all = [deeper(34)];
			await waitFor(() => expect(shown).toHaveTextContent('Deeper, 34%'));
			await userEvent.click(shown);
			await userEvent.click(await screen.findByRole('menuitem', { name: 'Cancel deeper analysis' }));
			await waitFor(() => expect(shown).toHaveTextContent('Quick review'));
			await expect(screen.queryByText('The deeper review is ready.')).toBeNull();
		});
		await animationsSettled(document.body);
	}}
/>

<!-- Verifies: FR-REV-10 -->
<Story
	name="Choosing the depth"
	globals={small}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Review shown: Quick review' }));
		await userEvent.click(await screen.findByRole('menuitem', { name: 'Analyze deeper…' }));
		await screen.findByRole('dialog', { name: 'Analyze deeper' });
		await animationsSettled(document.body);
	}}
/>

<Story
	name="Nothing deeper to choose"
	globals={desktop}
	template={app}
	beforeEach={given({
		opened,
		report: { ...DEEP, deep: { kind: 'seconds', value: 30 } },
		deepChoices: []
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const shown = await canvas.findByRole('button', { name: 'Review shown: 30 seconds per position' });
		await userEvent.click(shown);
		await userEvent.click(await screen.findByRole('menuitem', { name: 'Analyze deeper…' }));
		const dialog = await screen.findByRole('dialog', {
			description: 'There is nothing deeper to choose. This game has the deepest review already.'
		});
		await expect(within(dialog).getByRole('button', { name: 'Start' })).toBeDisabled();
		await animationsSettled(document.body);
	}}
/>

<!-- Verifies: FR-REV-10 -->
<Story
	name="Deep review"
	globals={desktop}
	template={app}
	beforeEach={given({ opened, report: DEEP })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const shown = await canvas.findByRole('button', { name: 'Review shown: Depth 22' });
		await userEvent.click(shown);
		await expect(await screen.findByRole('menuitemradio', { name: 'Depth 22' })).toBeChecked();
		await userEvent.click(screen.getByRole('menuitemradio', { name: 'Quick review' }));
		await expect(callsOf('show_review')).toEqual([{ pass: 'quick' }]);
		await waitFor(() => expect(shown).toHaveTextContent('Quick review'));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await userEvent.click(shown);
		await animationsSettled(document.body);
	}}
/>

<Story name="Small window" globals={small} template={app} beforeEach={given()} />

<!-- The list of moves has no size while the summary is open. Verifies: FR-REV-05, FR-REV-06 -->
<Story
	name="Moves after the summary"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const inView = (name: RegExp) => {
			const move = canvas.getByRole('button', { name, current: 'step' });
			const list = move.closest('[data-slot=scroll-area-viewport]')!.getBoundingClientRect();
			const { top, bottom } = move.getBoundingClientRect();
			return list.height > 0 && top >= list.top - 1 && bottom <= list.bottom + 1;
		};
		await canvas.findByRole('slider');
		await userEvent.click(canvas.getByRole('tab', { name: 'Summary' }));
		await userEvent.keyboard('nnn');
		await userEvent.click(canvas.getByRole('tab', { name: 'Moves' }));
		await waitFor(() => expect(inView(/^a3\s*Mistake$/)).toBe(true));
		// Also when the window gets smaller.
		const screen = canvasElement.querySelector<HTMLElement>('.h-screen')!;
		screen.style.height = '40rem';
		await waitFor(() => expect(inView(/^a3\s*Mistake$/)).toBe(true));
		screen.style.height = '';
		// And back from the end of the list to a move near its start.
		await userEvent.click(canvas.getByRole('button', { name: 'Last move' }));
		await userEvent.click(canvas.getByRole('tab', { name: 'Summary' }));
		await userEvent.click(canvas.getAllByRole('button', { name: /e6/ })[0]!);
		await userEvent.click(canvas.getByRole('tab', { name: 'Moves' }));
		await waitFor(() => expect(inView(/^Be6\s*Mistake$/)).toBe(true));
		// Also when nothing is drawn in between, as on a busy computer.
		await userEvent.click(canvas.getByRole('button', { name: 'Last move' }));
		await new Promise((drawn) => requestAnimationFrame(() => setTimeout(drawn)));
		canvas.getByRole('tab', { name: 'Summary' }).click();
		await tick();
		canvas.getAllByRole('button', { name: /e6/ })[0]!.click();
		await tick();
		canvas.getByRole('tab', { name: 'Moves' }).click();
		await waitFor(() => expect(inView(/^Be6\s*Mistake$/)).toBe(true));
	}}
/>
<Story name="Phone" globals={phone} template={app} beforeEach={given()} />
