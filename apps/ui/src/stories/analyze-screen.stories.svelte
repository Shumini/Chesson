<!-- The Analyze screen (UF-10). `mock-analysis.ts` stands in for Rust. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { toast } from 'svelte-sonner';
	import { expect, screen, spyOn, userEvent, waitFor, within } from 'storybook/test';
	import ActionCenter from '#lib/actions/ActionCenter.svelte';
	import { Analyze } from '#lib/analyze/analyze.svelte.ts';
	import AnalyzeScreen from '#lib/analyze/AnalyzeScreen.svelte';
	import Messages from '#lib/layout/Messages.svelte';
	import { sounds } from '#lib/sounds/sounds.svelte.ts';
	import { START } from './chessboard-positions.ts';
	import { animationsSettled } from './helpers.ts';
	import { asked, LINES, mockAnalysis, type Mock } from './mock-analysis.ts';
	import { EMPTY, SIDE_LINES, study } from './studies.ts';
	import { mod } from '../../.storybook/keys.ts';

	const desktop = { viewport: { value: 'desktop' } };
	const small = { viewport: { value: 'small' } };
	const phone = { viewport: { value: 'phone' } };

	const { Story } = defineMeta({
		title: 'Analyze/Screen',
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

	const given = (mock?: Mock) => () => {
		// Messages belong to the page, not to a story.
		toast.dismiss();
		return mockAnalysis(mock);
	};

	const seen = (text: string | RegExp) =>
		waitFor(() =>
			expect(screen.getByText(text, { selector: '[data-title], [data-description]' })).toBeVisible()
		);

	/** The changes of the analysis that the page has asked for. */
	const changes = () =>
		asked.mock.calls
			.filter(([command]) => command === 'change_study')
			.map(([, args]) => (args as { change: unknown }).change);

	const orders = () =>
		asked.mock.calls
			.filter(([command]) => command === 'start_analysis')
			.map(([, args]) => (args as { order: { at: number; lines: number; isThreat: boolean } }).order);

	/** For the check of the sizes, which a message can hide. */
	const withoutMessages = async () => {
		toast.dismiss();
		await waitFor(() => expect(document.querySelector('[data-sonner-toast]')).toBeNull());
	};

	const paste = (target: Element, text: string) => {
		const clipboardData = new DataTransfer();
		clipboardData.setData('text/plain', text);
		const event = new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true });
		target.dispatchEvent(event);
		return event;
	};

	const GAME = '1. e4 e5 2. Nf3 *';
	const TWO_KINGS = '4k3/8/8/8/8/8/8/K3K3 w - - 0 1';
	const CHECK = study('4k3/8/8/8/8/8/8/3QK3 w - - 0 1', [
		['Qe2+', 0, '4k3/8/8/8/8/8/4Q3/4K3 b - - 1 1', { uci: 'd1e2', isCheck: true }]
	]);
	const MATE = study(START.fen, [
		['f3', 0, 'rnbqkbnr/pppppppp/8/8/8/5P2/PPPPP1PP/RNBQKBNR b KQkq - 0 1'],
		['e5', 1, 'rnbqkbnr/pppp1ppp/8/4p3/8/5P2/PPPPP1PP/RNBQKBNR w KQkq - 0 2'],
		['g4', 2, 'rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2'],
		[
			'Qh4#',
			3,
			'rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3',
			{ uci: 'd8h4', isCheck: true, status: 'checkmate' }
		]
	]);
</script>

{#snippet app()}
	<div class="h-screen bg-background">
		<Messages duration={Number.POSITIVE_INFINITY} />
		<ActionCenter navigate={() => {}} />
		<AnalyzeScreen analyze={new Analyze()} />
	</div>
{/snippet}

<!-- Verifies: FR-ANA-01, FR-ANA-06 -->
<Story
	name="Start position"
	globals={desktop}
	template={app}
	beforeEach={given()}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText('Stockfish 19')).toBeVisible();
		await expect(canvas.getByText(/Depth 24.*1\.24M positions\/s/)).toBeVisible();
		const lines = within(canvas.getByRole('list', { name: 'Best lines' })).getAllByRole('listitem');
		await expect(lines).toHaveLength(3);
		await expect(lines[0]).toHaveTextContent('+0.34 e4 e5 Nf3');
		await expect(lines[2]).toHaveTextContent('-0.07 f4 d5 Nf3');
		await expect(canvas.getByRole('meter', { name: 'Evaluation' })).toHaveAttribute(
			'aria-valuetext',
			'+0.34'
		);
		// One arrow for each line.
		await waitFor(() => expect(canvasElement.querySelectorAll('[data-slot=board-arrow]')).toHaveLength(3));

		// The switch and the menu.
		await userEvent.click(canvas.getByRole('button', { name: 'Engine options' }));
		await userEvent.click(await screen.findByRole('menuitemradio', { name: '1 line' }));
		await waitFor(() => expect(orders().at(-1)).toMatchObject({ lines: 1 }));
		await userEvent.click(screen.getByRole('menuitemcheckbox', { name: 'Arrows on the board' }));
		await waitFor(() => expect(canvasElement.querySelectorAll('[data-slot=board-arrow]')).toHaveLength(0));
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await animationsSettled(document.body);
		await userEvent.click(canvas.getByRole('switch', { name: 'Engine' }));
		await expect(canvas.getByText('The engine is off.')).toBeVisible();
		await expect(asked.mock.lastCall?.[0]).toBe('stop_analysis');
		await userEvent.click(canvas.getByRole('switch', { name: 'Engine' }));
		await expect(await canvas.findByText(/Depth 24/)).toBeVisible();
	}}
/>

<!-- Verifies: FR-ANA-03 -->
<Story
	name="Side lines"
	globals={desktop}
	template={app}
	beforeEach={given({ study: SIDE_LINES })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const move = (name: string, i = 0) => canvas.getAllByRole('button', { name })[i]!;
		await canvas.findByRole('list', { name: 'Moves' });

		// The arrow keys go through the moves, and down to a side line.
		await userEvent.keyboard('{ArrowRight}');
		await expect(move('e4')).toHaveAttribute('aria-current', 'step');
		await userEvent.keyboard('{ArrowRight}{ArrowDown}');
		await expect(move('1... c5')).toHaveAttribute('aria-current', 'step');
		await waitFor(() => expect(canvas.getByText('Black: c5.')).toBeInTheDocument());
		await waitFor(() => expect(orders().at(-1)).toMatchObject({ at: 5 }));
		await userEvent.keyboard('{End}');
		await expect(move('2... d6')).toHaveAttribute('aria-current', 'step');
		await userEvent.keyboard('{Home}');
		await expect(canvas.getByRole('button', { name: 'Previous move' })).toBeDisabled();

		// Everything that can be done with a move of a side line.
		const choose = async (name: string) => {
			await userEvent.pointer({ target: move('1... c5'), keys: '[MouseRight]' });
			await userEvent.click(await screen.findByRole('menuitem', { name }));
			await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
			await animationsSettled(document.body);
		};
		await choose('Move this line up');
		await waitFor(() => expect(changes().at(-1)).toEqual({ kind: 'promote', id: 5 }));
		await choose('Make this the main line');
		await waitFor(() => expect(changes().at(-1)).toEqual({ kind: 'makeMainLine', id: 5 }));
		await choose('Add a comment');
		const field = await canvas.findByRole('textbox', { name: 'Comment on 1... c5' });
		await waitFor(() => expect(field).toHaveFocus());
		await userEvent.type(field, `Sharper${mod('{Enter}')}`);
		await waitFor(() => expect(changes().at(-1)).toEqual({ kind: 'comment', id: 5, text: 'Sharper' }));
		await waitFor(() => expect(field).not.toBeInTheDocument());

		// What is deleted can come back.
		await choose('Delete from here');
		await waitFor(() => expect(changes().at(-1)).toEqual({ kind: 'delete', id: 5 }));
		const message = await screen.findByText('Deleted from 1... c5 on.');
		await userEvent.click(within(message.closest('li')!).getByRole('button', { name: 'Undo' }));
		await waitFor(() => expect(changes().at(-1)).toEqual({ kind: 'undo' }));
		await withoutMessages();
	}}
/>

<!-- Verifies: FR-ANA-01, FR-ANA-06, FR-ACC-05 -->
<Story
	name="Threat"
	globals={desktop}
	template={app}
	beforeEach={given({
		study: SIDE_LINES,
		news: ({ at, isThreat }) => ({
			lines: isThreat
				? [{ ...LINES[0]!, score: { kind: 'mate', value: -1 }, first: 'd8h4', sans: ['Qh4#'] }]
				: [{ ...LINES[0]!, score: { kind: 'cp', value: 34 + 100 * at }, whitePercent: 53 + 9 * at }]
		})
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const bar = canvas.getByRole('meter');
		await waitFor(() => expect(bar).toHaveAttribute('aria-valuetext', '+0.34'));
		const threat = canvas.getByRole('button', { name: 'Show the threat' });
		await userEvent.click(threat);
		await expect(threat).toHaveAttribute('aria-pressed', 'true');
		// A line around it, so that not only a colour says that it is on (FR-ACC-05).
		await waitFor(() => expect(getComputedStyle(threat).borderTopColor).not.toBe('rgba(0, 0, 0, 0)'));
		await expect(getComputedStyle(threat).borderTopWidth).toBe('1px');
		await waitFor(() => expect(orders().at(-1)).toMatchObject({ isThreat: true }));
		const lines = await canvas.findByRole('list', { name: 'Threats' });
		await waitFor(() => expect(lines).toHaveTextContent('-M1 Qh4#'));
		await waitFor(() =>
			expect(canvasElement.querySelector('[data-slot=board-arrow]')).toHaveAttribute(
				'stroke',
				'var(--board-arrow-threat)'
			)
		);
		// A threat doesn't say who is better, so the bar keeps what the engine said about the position.
		await expect(bar).toHaveAttribute('aria-valuetext', '+0.34');
		// It evaluates a new position first, and then looks for the threat there.
		const before = orders().length;
		await userEvent.keyboard('{ArrowRight}');
		await waitFor(() => expect(bar).toHaveAttribute('aria-valuetext', '+1.34'));
		await waitFor(() => expect(lines).toHaveTextContent('-M1 Qh4#'));
		await expect(orders().slice(before)).toMatchObject([
			{ at: 1, isThreat: false },
			{ at: 1, isThreat: true }
		]);
		await userEvent.keyboard('{ArrowLeft}');
		await waitFor(() => expect(bar).toHaveAttribute('aria-valuetext', '+0.34'));
		await animationsSettled(bar);
		const white = bar.firstElementChild!.getBoundingClientRect().height;
		await expect((100 * white) / bar.getBoundingClientRect().height).toBeCloseTo(53, 0);
	}}
/>

<!-- The threat is asked for when the engine has only glanced at the position, so it looks deeper before that. -->
<!-- Verifies: FR-ANA-01 -->
<Story
	name="Threat right after a move"
	globals={desktop}
	template={app}
	beforeEach={given({
		news: ({ isThreat }) => {
			const isGlance = !isThreat && orders().length === 1;
			const value = isGlance ? -500 : 34;
			return { depth: isGlance ? 3 : 24, lines: [{ ...LINES[0]!, score: { kind: 'cp', value } }] };
		}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const bar = canvas.getByRole('meter');
		await waitFor(() => expect(bar).toHaveAttribute('aria-valuetext', '-5.00'));
		await userEvent.click(canvas.getByRole('button', { name: 'Show the threat' }));
		await waitFor(() => expect(bar).toHaveAttribute('aria-valuetext', '+0.34'));
		await waitFor(() => expect(orders().map(({ isThreat }) => isThreat)).toEqual([false, false, true]));
	}}
/>

<!-- The side to move is in check, so there is nothing that the other side could threaten. That is said at once, while
     the engine still evaluates the position for the bar. -->
<Story
	name="No threat in check"
	globals={small}
	template={app}
	beforeEach={given({ study: CHECK, left: { at: 1 }, nothingToFind: true, news: { depth: 3 } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(canvas.getByRole('button', { name: 'Show the threat' }));
		await expect(await canvas.findByText(/^There is no threat/)).toBeVisible();
		await waitFor(() => expect(canvas.getByRole('meter')).toHaveAttribute('aria-valuetext', '+0.34'));
	}}
/>

<Story
	name="Game over"
	globals={desktop}
	template={app}
	beforeEach={given({ study: MATE, news: { state: { kind: 'gameOver' }, depth: 0, lines: [] } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('list', { name: 'Moves' });
		await userEvent.keyboard('{End}');
		await expect(await canvas.findByText('Checkmate. Black wins.')).toBeVisible();
		await expect(await canvas.findByText('The game is over in this position.')).toBeVisible();
		await expect(canvas.getByRole('meter')).toHaveAttribute('aria-valuenow', '0');
		await expect(canvas.getByRole('meter')).toHaveAttribute('aria-valuetext', '0–1');
		await expect(canvas.getByRole('combobox', { name: 'Type a move' })).toBeDisabled();
	}}
/>

<!-- Verifies: FR-APP-09 -->
<Story
	name="Time limit reached"
	globals={desktop}
	template={app}
	beforeEach={given({ news: { state: { kind: 'timeUp' } } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByText(/^Depth \d+, time limit reached$/)).toBeVisible();
		await expect(
			within(canvas.getByRole('list', { name: 'Best lines' })).getAllByRole('listitem')[0]
		).toBeVisible();
		const before = orders().length;
		await userEvent.click(canvas.getByRole('button', { name: 'Think longer' }));
		await waitFor(() => expect(orders()).toHaveLength(before + 1));
	}}
/>

<!-- Verifies: NFR-REL-02 -->
<Story
	name="Engine failed"
	globals={desktop}
	template={app}
	beforeEach={given({
		news: {
			state: {
				kind: 'failed',
				failure: 'crashed',
				lastWords: ['info string NNUE evaluation', 'Illegal instruction']
			},
			lines: []
		}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const alert = await canvas.findByRole('alert');
		await expect(alert).toHaveTextContent('The engine stopped by itself, twice in a row.');
		await userEvent.click(within(alert).getByText('What the engine wrote'));
		await expect(within(alert).getByText(/Illegal instruction/)).toBeVisible();
		const before = orders().length;
		await userEvent.click(within(alert).getByRole('button', { name: 'Try again' }));
		await waitFor(() => expect(orders()).toHaveLength(before + 1));
	}}
/>

<!-- Verifies: FR-ANA-04, FR-APP-14 -->
<Story
	name="Pasted"
	globals={desktop}
	template={app}
	beforeEach={given({
		study: SIDE_LINES,
		change: (change) => {
			if (change.kind !== 'load') return undefined;
			if (change.text === GAME) return { kind: 'changed', study: EMPTY, at: 0, hasCutLines: true };
			return { kind: 'refused', reason: { kind: 'illegal', problems: ['tooManyWhiteKings'] } };
		}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await canvas.findByRole('list', { name: 'Moves' });
		// A position that breaks a rule is refused with the reason, and nothing changes.
		paste(document.body, TWO_KINGS);
		await seen('White has more than one king.');
		await expect(canvas.getByRole('list', { name: 'Moves' })).toBeVisible();
		// Also from the field for moves, where a move is still a move.
		const field = canvas.getByRole('combobox', { name: 'Type a move' });
		await expect(paste(field, 'Nf3').defaultPrevented).toBe(false);
		await expect(paste(field, GAME).defaultPrevented).toBe(true);
		await expect(changes().at(-1)).toEqual({ kind: 'load', text: GAME });
		await seen('Analysis replaced.');
		await seen(/^Some side lines are cut short/);
		await withoutMessages();
	}}
/>

<!-- A comment that is being written belongs to the analysis before, whose moves had the same numbers. -->
<Story
	name="Pasted while a comment is open"
	globals={desktop}
	template={app}
	beforeEach={given({
		study: SIDE_LINES,
		change: () => ({ kind: 'changed', study: SIDE_LINES, at: 0, hasCutLines: false })
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.pointer({
			target: await canvas.findByRole('button', { name: '1... c5' }),
			keys: '[MouseRight]'
		});
		await userEvent.click(await screen.findByRole('menuitem', { name: 'Add a comment' }));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await animationsSettled(document.body);
		await userEvent.type(await canvas.findByRole('textbox', { name: 'Comment on 1... c5' }), 'Sharper');
		paste(document.body, GAME);
		await waitFor(() => expect(canvas.queryByRole('textbox', { name: /^Comment/ })).toBeNull());
		await withoutMessages();
	}}
/>

<!-- A position without moves is an analysis too. Verifies: FR-ANA-08, FR-APP-14, FR-ACC-04 -->
<Story
	name="Position without moves"
	globals={small}
	template={app}
	beforeEach={given({ study: study('4k3/8/8/8/8/8/4P3/4K3 w - - 0 1', []) })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await waitFor(() => expect(canvas.getByRole('button', { name: 'Save' })).toBeEnabled());
		canvas.getByRole('gridcell', { name: 'e1, white king' }).focus();
		await userEvent.keyboard('d');
		const dialog = await screen.findByRole('dialog', { name: 'This position in words' });
		await animationsSettled(document.body);
		await expect(within(dialog).getByText('White: king on e1, pawn on e2.')).toBeVisible();
		await userEvent.click(within(dialog).getByRole('tab', { name: 'By rank' }));
		await expect(within(dialog).getByText('Black, rank 8: king on e8.')).toBeVisible();
		await userEvent.keyboard('{Escape}');
		await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
		await animationsSettled(document.body);
		paste(document.body, GAME);
		await seen('Analysis replaced.');
		await withoutMessages();
	}}
/>

<!-- Verifies: FR-ANA-08 -->
<Story
	name="Saved"
	globals={small}
	template={app}
	beforeEach={given({ study: { ...SIDE_LINES, white: 'Anna Lindqvist', black: 'Marek Dvorak' } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await expect(await canvas.findByRole('heading', { name: 'Anna Lindqvist – Marek Dvorak' })).toBeVisible();
		await userEvent.click(canvas.getByRole('button', { name: 'Save' }));
		await seen('Saved among your games.');
		// The message lies on the moves, not on the controls that it came from, and not on the board.
		await animationsSettled(document.body);
		const message = screen.getByText('Saved among your games.').closest('li')!.getBoundingClientRect();
		const field = canvas.getByRole('combobox', { name: 'Type a move' }).getBoundingClientRect();
		const board = canvasElement.querySelector('[data-slot="chessboard"]')!.getBoundingClientRect();
		await expect(message.bottom).toBeLessThanOrEqual(field.top);
		await expect(message.left).toBeGreaterThanOrEqual(board.right);
		await expect(canvas.getByRole('button', { name: 'Saved' })).toBeDisabled();
		await withoutMessages();
	}}
/>

<!-- After a start of the app the analysis is as the player left it: the move, and the side it is seen from. -->
<!-- Verifies: FR-APP-11, FR-APP-05 -->
<Story
	name="Left open"
	globals={desktop}
	template={app}
	beforeEach={given({ study: SIDE_LINES, left: { at: 6, fromBlack: true } })}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		const moves = await canvas.findByRole('list', { name: 'Moves' });
		await waitFor(() =>
			expect(moves.querySelector('[aria-current="step"]')).toHaveAttribute('data-move', '6')
		);
		await waitFor(() => expect(asked).toHaveBeenCalledWith('look_at_move', { at: 6, fromBlack: true }));

		// The shortcuts of a single letter work once the board was clicked, and the arrow keys still go through the moves.
		const board = canvasElement.querySelector('cg-board')!;
		await userEvent.keyboard('f');
		await expect(asked).not.toHaveBeenCalledWith('look_at_move', { at: 6, fromBlack: false });
		await userEvent.pointer({ target: board, keys: '[MouseLeft]' });
		await userEvent.keyboard('f{ArrowLeft}');
		await waitFor(() => expect(asked).toHaveBeenLastCalledWith('look_at_move', { at: 5, fromBlack: false }));
	}}
/>

<!-- Verifies: FR-ANA-02 -->
<Story
	name="Set up"
	globals={desktop}
	template={app}
	beforeEach={given({
		check: ({ board }) =>
			(board.match(/K/g)?.length ?? 0) > 1 ? { fen: null, problems: ['tooManyWhiteKings'] } : {}
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Set up' }));
		await expect(canvas.getByRole('heading', { name: 'Set up a position' })).toBeVisible();
		await waitFor(() => expect(asked.mock.calls.map(([command]) => command)).toContain('stop_analysis'));
		const analyse = canvas.getByRole('button', { name: 'Analyze' });
		await waitFor(() => expect(analyse).toBeEnabled());

		// A second king, with the keyboard only.
		await userEvent.click(canvas.getByRole('radio', { name: 'white king' }));
		canvas.getByRole('gridcell', { name: 'e2, white pawn' }).focus();
		await userEvent.keyboard('{ArrowUp}{ArrowUp}{Enter}');
		await expect(await canvas.findByText('White has more than one king.')).toBeVisible();
		await expect(analyse).toBeDisabled();
		await expect(canvas.getByRole('gridcell', { name: 'e4, white king' })).toBeInTheDocument();
		await userEvent.keyboard('{Delete}');
		await waitFor(() => expect(analyse).toBeEnabled());

		await userEvent.click(canvas.getByRole('radio', { name: 'Black' }));
		await userEvent.click(analyse);
		await waitFor(() =>
			expect(changes().at(-1)).toEqual({ kind: 'load', text: `${START.fen.split(' ')[0]} b - - 0 1` })
		);
		await expect(await canvas.findByRole('heading', { name: 'Analysis board' })).toBeVisible();
	}}
/>

<Story
	name="Set up, phone"
	globals={phone}
	template={app}
	beforeEach={given({
		check: () => ({
			fen: null,
			problems: ['tooManyWhiteKings', 'pawnOnLastRank'],
			castling: { whiteShort: true, whiteLong: true, blackShort: false, blackLong: false },
			enPassant: ['d6', 'f6']
		})
	})}
	play={async ({ canvasElement }) => {
		const canvas = within(canvasElement);
		await userEvent.click(await canvas.findByRole('button', { name: 'Set up' }));
		await expect(await canvas.findByRole('checkbox', { name: 'Black, kingside' })).toBeDisabled();
		await expect(canvas.getByRole('radiogroup', { name: 'En passant' })).toBeInTheDocument();
	}}
/>

<Story
	name="Phone"
	globals={phone}
	template={app}
	beforeEach={given({ study: SIDE_LINES })}
	play={async ({ canvasElement }) => {
		const bar = await within(canvasElement).findByRole('meter');
		// It lies across the top of the board, so that the board keeps its width (C-9).
		await waitFor(() => expect(bar.clientHeight).toBe(8));
		await expect(bar.clientWidth).toBeGreaterThan(300);
	}}
/>

<Story name="Small window" globals={small} template={app} beforeEach={given({ study: SIDE_LINES })} />

<!-- One step forward sounds like a move that is played. Going back and jumping are silent. -->
<!-- Verifies: FR-UI-08 -->
<Story
	name="Sounds"
	template={app}
	beforeEach={given({ study: SIDE_LINES })}
	play={async () => {
		await waitFor(() => expect(screen.getByRole('button', { name: 'Next move' })).toBeEnabled());
		const heard = spyOn(AudioBufferSourceNode.prototype, 'start');
		await userEvent.keyboard('{ArrowRight}');
		await waitFor(() => expect(heard).toHaveBeenCalledTimes(1));
		await userEvent.keyboard('{ArrowRight}');
		await waitFor(() => expect(heard).toHaveBeenCalledTimes(2));
		await userEvent.keyboard('{ArrowLeft}{Home}{End}');
		sounds.change({ on: false });
		await userEvent.keyboard('{Home}{ArrowRight}');
		await expect(heard).toHaveBeenCalledTimes(2);
	}}
/>
