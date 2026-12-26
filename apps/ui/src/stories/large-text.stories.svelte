<!-- Every screen and window with text at 200%, on the smallest phone and in the smallest desktop window. After each
     story, `.storybook/cut-off.ts` checks that nothing is cut off. The tests run them once more with the normal text
     size and texts that are 40% longer (`.storybook/long-texts.ts`), so they must not look for the app's own texts. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import { toast } from 'svelte-sonner';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import { APP_NAME } from '#lib/app-name.ts';
	import type { GameDto_Serialize as Game } from '#lib/bindings.ts';
	import ShortcutsCard from '#lib/actions/ShortcutsCard.svelte';
	import BoardCard from '#lib/board/BoardCard.svelte';
	import { Analyze } from '#lib/analyze/analyze.svelte.ts';
	import AnalyzeScreen from '#lib/analyze/AnalyzeScreen.svelte';
	import Chessboard from '#lib/board/Chessboard.svelte';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import AboutCard from '#lib/about/AboutCard.svelte';
	import LicencesDialog from '#lib/about/LicencesDialog.svelte';
	import HelpDialog from '#lib/help/HelpDialog.svelte';
	import ReportDialog from '#lib/help/ReportDialog.svelte';
	import AccountDialog from '#lib/accounts/AccountDialog.svelte';
	import AccountsSetting from '#lib/accounts/AccountsSetting.svelte';
	import SyncDialog from '#lib/accounts/SyncDialog.svelte';
	import DisplayCard from '#lib/design/DisplayCard.svelte';
	import BackgroundCard from '#lib/jobs/BackgroundCard.svelte';
	import JobsSheet from '#lib/jobs/JobsSheet.svelte';
	import NetworkCard from '#lib/network/NetworkCard.svelte';
	import { GameList } from '#lib/library/games.svelte.ts';
	import BackupsCard from '#lib/backup/BackupsCard.svelte';
	import PreparingScreen from '#lib/backup/PreparingScreen.svelte';
	import RecoveryScreen from '#lib/backup/RecoveryScreen.svelte';
	import RestoreDialog from '#lib/backup/RestoreDialog.svelte';
	import EraseCard from '#lib/your-data/EraseCard.svelte';
	import EraseDialog from '#lib/your-data/EraseDialog.svelte';
	import ExportCard from '#lib/your-data/ExportCard.svelte';
	import DataCard from '#lib/library/DataCard.svelte';
	import MoveDialog from '#lib/library/MoveDialog.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ReviewDialog from '#lib/review/ReviewDialog.svelte';
	import { Review } from '#lib/review/review.svelte.ts';
	import ReviewScreen from '#lib/review/ReviewScreen.svelte';
	import LatestGames from '#lib/library/LatestGames.svelte';
	import GamesScreen from '#lib/library/GamesScreen.svelte';
	import ImportDialog from '#lib/library/ImportDialog.svelte';
	import ProfileCard from '#lib/profile/ProfileCard.svelte';
	import PuzzlePacksCard from '#lib/puzzles/PuzzlePacksCard.svelte';
	import FirstStartScreen from '#lib/first-start/FirstStartScreen.svelte';
	import SoundsCard from '#lib/sounds/SoundsCard.svelte';
	import AppShell from '#lib/shell/AppShell.svelte';
	import FocusStrip from '#lib/today/FocusStrip.svelte';
	import PlanCard from '#lib/today/PlanCard.svelte';
	import TaskDone from '#lib/today/TaskDone.svelte';
	import { today } from '#lib/today/today.svelte.ts';
	import TodayPage from '../routes/+page.svelte';
	import AnalyzePage from '../routes/analyze/+page.svelte';
	import { BEFORE_RESTORE, daily, OFFERED } from './backups.ts';
	import ActionCenterDemo from './ActionCenterDemo.svelte';
	import { PROMOTION } from './chessboard-positions.ts';
	import { animationsSettled } from './helpers.ts';
	import { HELP, REPORT } from './help.ts';
	import { LICENCES } from './licences.ts';
	import { DEEP_CHOICES, MANY_CHOICES, mockAnalysis } from './mock-analysis.ts';
	import { mockLibrary } from './mock-library.ts';
	import { mockSettings } from './mock-settings.ts';
	import { GAME, GAME_STUDY, REVIEW } from './reviewed-game.ts';
	import { FULL_OFFER, STARTER, STARTER_OFFER } from './puzzle-packs.ts';
	import PuzzleScreen from '#lib/training/PuzzleScreen.svelte';
	import { Training, training as sharedTraining } from '#lib/training/training.svelte.ts';
	import { Mistakes, mistakes as sharedMistakes } from '#lib/training/mistakes.svelte.ts';
	import MistakeScreen from '#lib/training/MistakeScreen.svelte';
	import { mode } from '#lib/training/mode.svelte.ts';
	import { Rush } from '#lib/training/rush.svelte.ts';
	import RushScreen from '#lib/training/RushScreen.svelte';
	import TrainPage from '../routes/train/+page.svelte';
	import type { RushMock } from './mock-rush.ts';
	import { BEGUN, DONE, FIRST, withoutPuzzles as needingPack } from './mock-today.ts';
	import { mockTraining } from './mock-training.ts';
	import SettingsDemo from './SettingsDemo.svelte';
	import { UPDATES } from './updates.ts';
	import UpdatesCard from '#lib/updates/UpdatesCard.svelte';
	import { SIDE_LINES } from './studies.ts';
	import { mod } from '../../.storybook/keys.ts';

	const phone = { viewport: { value: 'phone' } };
	const tablet = { viewport: { value: 'tablet' } };
	const desktop = { viewport: { value: 'desktop' } };

	const DEEPER = {
		title: m.review_deeper_title(),
		about: m.review_deeper_about(),
		none: m.review_deeper_none()
	};
	const MANY = {
		title: m.review_many_title(),
		about: m.review_many_about({ app: APP_NAME }),
		none: m.review_many_none()
	};

	const { Story } = defineMeta({
		title: 'Layout/Large text',
		tags: ['screen'],
		parameters: {
			layout: 'fullscreen',
			textSize: 200,
			viewport: {
				options: {
					phone: { name: 'Smallest phone', styles: { width: '360px', height: '640px' } },
					tablet: { name: 'Tablet', styles: { width: '768px', height: '1024px' } },
					desktop: { name: 'Smallest desktop window', styles: { width: '960px', height: '640px' } }
				}
			}
		}
	});

	let training = $state.raw(new Training());
	const withPuzzle = async () => {
		const cleanUp = mockTraining();
		training = new Training();
		await training.open();
		return cleanUp;
	};
	const withoutPuzzles = () => {
		sharedTraining.state = null;
		sharedTraining.board.lay(null);
		return mockTraining({ empty: true });
	};
	const withPlan =
		(plan: typeof BEGUN, { empty = false, ...more }: { empty?: boolean; latest?: null } = {}) =>
		() => {
			today.plan = null;
			return mockTraining({ empty, today: { plan, ...more } });
		};
	const playPlan = async () => void (await screen.findAllByRole('article'));
	let mistakes = $state.raw(new Mistakes());
	/** All of them were solved before, so every text is there. */
	const withMistake = async () => {
		const cleanUp = mockTraining({ mistakes: { puzzles: 14, solved: 14 } });
		mistakes = new Mistakes();
		await mistakes.open();
		return cleanUp;
	};
	const withoutMistakes = () => {
		sharedMistakes.state = null;
		sharedMistakes.board.lay(null);
		mode.now = 'mistakes';
		const cleanUp = mockTraining({ mistakes: { mine: 2, puzzles: 0, solved: 0 } });
		return () => {
			cleanUp();
			mode.now = 'rated';
		};
	};
	let rush = $state.raw(new Rush());
	const withRush = (run: RushMock['run']) => async () => {
		const cleanUp = mockTraining({ rush: { run } });
		rush = new Rush();
		await rush.open();
		return () => {
			rush.leave();
			cleanUp();
		};
	};
	const RUNNING = { kind: 'fiveMinutes', went: [true, false, true] } as const;
	const OVER = { kind: 'survival', went: [true, false, true, false, true, false], end: 'missed' } as const;
	/** Opens a tab by its place, and waits for what is on it. */
	const playTab =
		(place: number, shows: string) =>
		async ({ canvasElement }: { canvasElement: HTMLElement }) => {
			await userEvent.click(within(canvasElement).getAllByRole('tab')[place]!);
			await waitFor(() => expect(canvasElement.querySelector(shows)).toBeVisible());
		};
	/** With the solution, which has the most to say. */
	const playPuzzle = async ({ canvasElement }: { canvasElement: HTMLElement }) => {
		const verdict = canvasElement.querySelector('[data-slot=puzzle-verdict]')!;
		// The opponent moves first.
		await waitFor(() => expect(canvasElement.querySelector('ol li')).toBeVisible());
		await userEvent.click(within(canvasElement).getAllByRole('button')[1]!);
		await waitFor(() => expect(verdict.querySelector('[data-slot=rating-change]')).toBeVisible());
	};

	/** With the solution, after the menu and the hint. */
	const playMistake = async ({ canvasElement }: { canvasElement: HTMLElement }) => {
		await waitFor(() => expect(canvasElement.querySelector('ol li')).toBeVisible());
		await userEvent.click(within(canvasElement).getAllByRole('button')[2]!);
		await waitFor(() => expect(canvasElement.querySelector('[data-slot=lesson]')).toBeVisible());
	};

	const games = Array.from({ length: 30 }, (_, i): Game => ({
		id: i,
		source: 'pgn',
		white: 'van der Berg, Willem-Alexander Johannes',
		black: 'Anna Lindqvist',
		whiteElo: 1500,
		blackElo: 1480,
		result: '1/2-1/2',
		speed: 'classical',
		timeControl: '40/7200:3600',
		playedOn: '2026-12-20',
		moves: 112,
		mySide: 'black',
		outcome: 'drawn',
		excluded: i === 2,
		eco: 'C60',
		opening: 'Ruy Lopez: Morphy Defense, Anderssen Variation',
		whiteAccuracy: 81.6,
		blackAccuracy: 74.2
	}));
	const read = mockLibrary(games);
	const times = ['180', '180+1', '180+2', '300', '300+3'].map((timeControl, id): Game => ({
		...games[0]!,
		id,
		speed: 'blitz',
		timeControl
	}));
	const readTimes = mockLibrary([...times, ...games]);

	const sync = {
		totals: { read: 0, stored: 0, continued: 0, alreadyPresent: 0, variants: 0, broken: 0 },
		filtered: 0,
		problems: [],
		done: 0,
		of: null,
		waitingUntil: null
	};
	const offer = {
		names: ['club-2025.pgn'],
		fileCount: 1,
		games: 12_000,
		regulars: [
			{ name: 'van der Berg, Willem-Alexander Johannes', games: 7400 },
			{ name: 'anna_l77', games: 4600 }
		],
		unreadable: []
	};

	const totals = { read: 12_000, stored: 11_940, continued: 0, alreadyPresent: 45, variants: 3, broken: 12 };
	const problems = Array.from({ length: 12 }, (_, i) => i * 7 + 3);
	const reason = 'Illegal move Rxe8 in position rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2';

	const inAnalysis = () => mockAnalysis({ study: SIDE_LINES });

	let review = $state.raw(new Review());

	/** At a mistake, where the most is said, or with the recap in front. */
	const opening = (isRecapOpen: boolean) => async () => {
		const cleanUp = mockAnalysis({ opened: { game: GAME, study: GAME_STUDY }, report: REVIEW });
		review = new Review();
		await review.open(GAME);
		review.goTo(21);
		review.isRecapOpen = isRecapOpen;
		return cleanUp;
	};

	/** Chessground fits its squares to the board a moment after the board has got its size. */
	async function playAnalysis({ canvasElement }: { canvasElement: HTMLElement }) {
		const width = (selector: string) =>
			canvasElement.querySelector(selector)?.getBoundingClientRect().width ?? 0;
		await waitFor(() => expect(width('cg-container')).toBeGreaterThan(0));
		await waitFor(() => expect(width('cg-container')).toBe(width('[data-slot="chessboard"]')));
		// The engine's lines, or the moves of the review.
		await waitFor(() => expect(canvasElement.querySelector('[data-slot="figurine"]')).not.toBeNull());
	}

	/** The editor has more in its panel than any other state of the screen. */
	async function playSetup({ canvasElement }: { canvasElement: HTMLElement }) {
		const setUp = canvasElement.querySelector<HTMLElement>(
			'[data-slot="card-footer"] > :last-child > :first-child'
		)!;
		await userEvent.click(setUp);
		await waitFor(() => expect(canvasElement.querySelectorAll('[type="radio"]').length).toBeGreaterThan(13));
	}

	async function opened() {
		const dialog = await screen.findByRole('dialog');
		await animationsSettled(document.body);
		return within(dialog);
	}

	async function playEmpty({ canvasElement }: { canvasElement: HTMLElement }) {
		const pieces = () => canvasElement.querySelector('[data-slot="pieces"]');
		await waitFor(() => expect(pieces()).not.toBeNull());
		await expect(within(canvasElement).getByRole('heading')).toBeVisible();
		// The pieces are only a picture, so the check for text that is cut off passes over them.
		const strip = pieces()!;
		const { left, right } = strip.getBoundingClientRect();
		await expect(left).toBeGreaterThanOrEqual(0);
		await expect(right).toBeLessThanOrEqual(window.innerWidth);
		for (const piece of strip.querySelectorAll('img')) {
			const box = piece.getBoundingClientRect();
			await expect(box.left).toBeGreaterThanOrEqual(left);
			await expect(box.right).toBeLessThanOrEqual(right);
			await expect(box.height).toBeCloseTo(box.width, 0);
		}
	}

	async function playList({ canvasElement }: { canvasElement: HTMLElement }) {
		// The story is in a window of that size, not only in a box.
		await expect([360, 960]).toContain(window.innerWidth);
		await waitFor(() =>
			expect(canvasElement.querySelectorAll('[role="listitem"]').length).toBeGreaterThan(3)
		);
		// The list scrolls sideways before a card gets too narrow for what is on it.
		for (const card of canvasElement.querySelectorAll('[data-slot="game-card"]')) {
			await expect(card.scrollWidth).toBeLessThanOrEqual(card.clientWidth);
		}
	}

	/** Every exact time is in the window, beside its kind or under it. */
	async function playTimes({ canvasElement }: { canvasElement: HTMLElement }) {
		await waitFor(() => expect(canvasElement.querySelector('[role="listitem"]')).not.toBeNull());
		await userEvent.click(canvasElement.querySelector('header [aria-haspopup="menu"]')!);
		const menu = await screen.findByRole('menu');
		await animationsSettled(document.body);
		await expect(menu.scrollWidth).toBe(menu.clientWidth);
		const choices = within(menu).getAllByRole('menuitemradio', { name: /\d\+\d/ });
		await expect(choices).toHaveLength(times.length);
		const { left, right } = menu.getBoundingClientRect();
		for (const choice of choices) {
			const box = choice.getBoundingClientRect();
			await expect(box.left).toBeGreaterThanOrEqual(left);
			await expect(box.right).toBeLessThanOrEqual(right);
		}
	}

	async function playPalette() {
		await userEvent.keyboard(mod('k'));
		const palette = await opened();
		// The last command can be reached.
		await userEvent.keyboard('{End}');
		await expect(palette.getAllByRole('option').at(-1)).toBeVisible();
	}

	async function playShortcuts() {
		await userEvent.keyboard('?');
		await opened();
	}

	/** The first action goes on waiting for its keys, because it refuses Enter. */
	async function playRefusedShortcut() {
		// Not one of the index, which has no buttons.
		const [change] = await within(screen.getByRole('main')).findAllByRole('button');
		const row = change!.closest('li')!;
		await userEvent.click(change!);
		await userEvent.keyboard('{Enter}');
		await expect(within(row).getByRole('alert')).toBeVisible();
	}

	/** Opens the one with the most texts. */
	async function playLicences() {
		const dialog = await opened();
		await userEvent.click(dialog.getByText('unicode-ident'));
		await expect(await dialog.findByText(/^MIT License/)).toBeInTheDocument();
	}

	async function playPromotion({ canvasElement }: { canvasElement: HTMLElement }) {
		const canvas = within(canvasElement);
		canvas.getByRole('gridcell', { name: /^e7\b/ }).focus();
		await userEvent.keyboard('{Enter}{ArrowUp}{Enter}');
		const dialog = await canvas.findByRole('dialog');
		await expect(dialog.scrollWidth).toBe(dialog.clientWidth);
		for (const piece of within(dialog).getAllByRole('button')) {
			await expect(piece.getBoundingClientRect().right).toBeLessThan(window.innerWidth);
		}
	}

	async function playMessage() {
		toast('Game deleted: van der Berg, Willem-Alexander Johannes against Anna Lindqvist', {
			description: '1 analysis goes with it.',
			action: { label: 'Undo', onClick: fn() }
		});
		const title = await screen.findByText(/^Game deleted/);
		await animationsSettled(document.body);
		await expect(getComputedStyle(title).fontSize).toBe('28px');
		await expect(getComputedStyle(screen.getByRole('button', { name: 'Undo' })).fontSize).toBe('24px');
	}

	const actions = {
		onaccount: fn(),
		onchoose: fn(),
		onpaste: fn(),
		onmark: fn(),
		onstart: fn(),
		oncancel: fn(),
		onclose: fn()
	};

	/** Goes on to a question of the first start, with everything on it that can be there. */
	async function playFirstStart(step: 1 | 2) {
		const next = async () => {
			const button = document.querySelector<HTMLElement>('[data-slot=first-start] button[type=submit]');
			await userEvent.click(button!);
		};
		await next();
		for (const field of await screen.findAllByRole('textbox')) await userEvent.type(field, 'annna');
		await waitFor(() => expect(document.querySelector('[aria-invalid=true]')).toBeInTheDocument());
		// Both answers are there, so nothing moves any more.
		await screen.findByText(/A_name_as_long_as_it_gets/);
		if (step === 1) return;
		await next();
		await screen.findAllByRole('radio');
		await next();
		await screen.findByRole('alert');
	}
</script>

{#snippet planOfToday()}
	<div class="h-screen bg-background">
		<AppShell path="/"><TodayPage /></AppShell>
	</div>
{/snippet}

{#snippet firstStart()}
	<div class="h-screen">
		<FirstStartScreen
			onask={(site, name) =>
				Promise.resolve(
					site === 'lichess'
						? { kind: 'found', name: 'A_name_as_long_as_it_gets' }
						: { kind: 'missing', reason: `Chess.com has no player named “${name}”.` }
				)}
			onfinish={() => Promise.resolve('The disk is full. Free some space and try again.')}
		/>
	</div>
{/snippet}

{#snippet recovery()}
	<div class="h-screen">
		<RecoveryScreen
			problem={{ kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest: daily(0, 1156) }}
			error="The disk is full. Free some space and try again."
			rescued={1150}
			onlook={fn()}
			onchoose={fn()}
			onretry={fn()}
			onrescue={fn()}
			onempty={fn()}
			onreport={fn()}
		/>
	</div>
{/snippet}

{#snippet restore()}
	<RestoreDialog backup={OFFERED} onrestore={fn()} onclose={fn()} />
{/snippet}

{#snippet erase()}
	<EraseDialog
		open
		tokenStays="The system's keychain can't be used: it is locked."
		onerase={fn()}
		onclose={fn()}
	/>
{/snippet}

{#snippet move()}
	<MoveDialog
		folder={{ id: 1, path: 'C:\\Users\\Anna\\OneDrive\\Chess', isSynced: true }}
		from="C:\Users\Anna\AppData\Local\app.chesson.desktop\library.sqlite"
		onmove={fn()}
		onclose={fn()}
	/>
{/snippet}

{#snippet preparing()}
	<div class="h-screen"><PreparingScreen /></div>
{/snippet}

{#snippet taskDone()}
	<div class="h-screen bg-background">
		<TaskDone task={DONE.tasks[2]!} plan={DONE} next={DONE.tasks[0]!} onnext={fn()} onback={fn()} />
	</div>
{/snippet}

{#snippet list({ from = read }: { from?: typeof read })}
	<div class="h-screen bg-background">
		<AppShell path="/history">
			<GamesScreen
				list={new GameList(from)}
				lastReview={GAME}
				importState={{ kind: 'idle' }}
				onimport={fn()}
				onopen={fn()}
				onreviewall={fn()}
				onanalyse={fn()}
				onexclude={fn()}
				ondelete={fn()}
			/>
		</AppShell>
	</div>
{/snippet}

{#snippet analysis()}
	<div class="h-screen bg-background">
		<AppShell path="/analyze"><AnalyzePage /></AppShell>
	</div>
{/snippet}

{#snippet reviewed()}
	<div class="h-screen bg-background">
		<AppShell path="/review">
			<ReviewScreen {review} onanalyse={fn()} />
		</AppShell>
	</div>
{/snippet}

{#snippet beginning()}
	<div class="h-screen bg-background">
		<AppShell path="/analyze">
			<AnalyzeScreen analyze={new Analyze()}>
				{#snippet start()}
					<LatestGames games={games.slice(0, 3)} onopen={fn()} onimport={fn()} onretry={fn()} />
				{/snippet}
			</AnalyzeScreen>
		</AppShell>
	</div>
{/snippet}

{#snippet settings()}
	<div class="grid gap-6 bg-background p-6">
		<ProfileCard
			profile={{
				name: 'Willem-Alexander Johannes van der Berg',
				otherNames: ['van der Berg, Willem-Alexander Johannes', 'W. A. J. van der Berg']
			}}
			onname={fn()}
			onmark={fn()}
		>
			<AccountsSetting
				accounts={[
					{
						id: 1,
						site: 'chesscom',
						name: 'WillemAlexanderVanDerBerg',
						filters: { speeds: ['rapid', 'classical'], rated: true, from: '2026-01-01', to: null },
						syncedAt: null,
						sync: {
							kind: 'failed',
							reason: 'Chess.com can’t be read right now: it answered with error 503.',
							report: sync
						},
						ended: 1
					}
				]}
				syncEveryHours={6}
				token={{ kind: 'refused' }}
				now={0}
				onadd={fn()}
				onedit={fn()}
				onremove={fn()}
				onsync={fn()}
				ondetails={fn()}
				oninterval={fn()}
				ontoken={fn()}
				ontokenretry={fn()}
				ontokenremove={fn()}
			/>
		</ProfileCard>
		<PlanCard settings={{ minutes: 30, tasks: 3 }} onchange={fn()} />
		<UpdatesCard
			state={{
				...UPDATES,
				failed: '0.12.10',
				problem: 'The update is damaged or not from the makers of Chesson. It was deleted.'
			}}
			version="0.12.0"
			onlook={fn()}
			ondownload={fn()}
			onrestart={fn()}
			onautomatic={fn()}
			onchannel={fn()}
			onpage={fn()}
			onnews={fn()}
		/>
		<DisplayCard />
		<BoardCard />
		<SoundsCard />
		<ShortcutsCard />
		<DataCard
			file={{
				path: 'C:\\Users\\Anna\\AppData\\Local\\app.chesson.desktop\\library.sqlite',
				bytes: 48_300_000,
				isMoved: true,
				canMove: true
			}}
			onopen={fn()}
			onmove={fn()}
			onmoveback={fn()}
		/>
		<BackupsCard
			made={{ backups: [BEFORE_RESTORE, daily(0, 1156)], trouble: null }}
			onsave={fn()}
			onchoose={fn()}
			onlook={fn()}
		/>
		<ExportCard onexport={fn()} />
		<PuzzlePacksCard
			installed={[STARTER]}
			offers={[{ ...STARTER_OFFER, version: '2027-01-02' }, FULL_OFFER]}
			jobs={[]}
			now={0}
			ondownload={fn()}
			ondelete={fn()}
			onlook={fn()}
			onjob={fn()}
		/>
		<EraseCard onask={fn()} />
		<AboutCard
			info={{ version: '0.1.0', scoringVersion: 2 }}
			engine="Stockfish 19"
			onsource={fn()}
			onlicences={fn()}
			onprivacy={fn()}
			onreport={fn()}
		/>
	</div>
{/snippet}

{#snippet background()}
	<!-- With the margin of the section on the smallest phone. -->
	<div class="grid gap-6 bg-background p-4">
		<BackgroundCard
			activity="failed"
			notifications
			automaticReviews={20}
			onjobs={fn()}
			onautomaticreviews={fn()}
			onnotifications={fn()}
		/>
		<NetworkCard
			offline
			hosts={[{ host: 'api.chess.com', name: 'Chess.com', purpose: 'games' }]}
			onoffline={fn()}
		/>
	</div>
{/snippet}

{#snippet jobs()}
	<JobsSheet
		open
		jobs={[
			{
				id: 1,
				work: { kind: 'sync', account: 1, site: 'chesscom', report: sync },
				state: { kind: 'paused' },
				progress: { done: 3, of: 10 },
				secondsLeft: null
			},
			{
				id: 2,
				work: { kind: 'sync', account: 1, site: 'lichess', report: sync },
				state: { kind: 'failed', reason: 'Lichess can’t be read right now: it answered with error 503.' },
				progress: null,
				secondsLeft: null
			}
		]}
		accounts={new Map([[1, 'WillemAlexanderVanDerBerg']])}
		now={0}
		onchange={fn()}
		ondetails={fn()}
		onclose={fn()}
	/>
{/snippet}

{#snippet account()}
	<AccountDialog
		open
		account={{
			id: 1,
			site: 'lichess',
			name: 'anna_l77',
			filters: { speeds: ['rapid'], rated: null, from: null, to: null },
			syncedAt: null,
			sync: { kind: 'none' },
			ended: null
		}}
		onsave={async () => null}
		oncancel={fn()}
		onclose={fn()}
	/>
{/snippet}

{#snippet puzzle()}
	<div class="h-screen bg-background"><PuzzleScreen {training} onanalyse={fn()} /></div>
{/snippet}

{#snippet solvingTask()}
	<div class="h-screen bg-background">
		{#snippet strip()}
			<FocusStrip task={BEGUN.tasks[1]!} onfinish={fn()} onexit={fn()} />
		{/snippet}
		<AppShell path="/train" {strip}>
			<PuzzleScreen {training} inTask={{ isFinished: false, onfinish: fn() }} onanalyse={fn()} />
		</AppShell>
	</div>
{/snippet}

{#snippet mistake()}
	<div class="h-screen bg-background"><MistakeScreen {mistakes} onanalyse={fn()} onreview={fn()} /></div>
{/snippet}

{#snippet rushing()}
	<div class="h-screen bg-background"><RushScreen {rush} onanalyse={fn()} /></div>
{/snippet}

<!-- Of the kind that is chosen. -->
{#snippet noPuzzles()}
	<div class="h-screen overflow-y-auto bg-background"><TrainPage /></div>
{/snippet}

{#snippet choose()}
	<ImportDialog open state={{ kind: 'idle' }} mine={[]} {...actions} />
{/snippet}

{#snippet counted()}
	<ImportDialog open state={{ kind: 'ready', offer }} mine={['anna_l77']} {...actions} />
{/snippet}

{#snippet importing()}
	<ImportDialog
		open
		state={{
			kind: 'importing',
			offer,
			totals: { read: 4500, stored: 4440, continued: 0, alreadyPresent: 45, variants: 3, broken: 12 }
		}}
		mine={[]}
		{...actions}
	/>
{/snippet}

{#snippet finished()}
	<ImportDialog
		open
		state={{
			kind: 'done',
			offer,
			report: {
				end: { kind: 'finished' },
				totals,
				broken: problems.map((number) => ({ file: 'league.pgn', number, line: number * 20, reason })),
				unreadable: []
			}
		}}
		mine={[]}
		{...actions}
	/>
{/snippet}

{#snippet synced()}
	<SyncDialog
		open
		account={{
			id: 1,
			site: 'chesscom',
			name: 'WillemAlexanderVanDerBerg',
			filters: { speeds: [], rated: null, from: null, to: null },
			syncedAt: null,
			sync: { kind: 'none' },
			ended: 1
		}}
		report={{
			...sync,
			totals,
			filtered: 310,
			problems: [{ what: 'https://www.chess.com/game/live/113250187', reason }]
		}}
		onclose={fn()}
	/>
{/snippet}

{#snippet promotion()}
	<Chessboard fen={PROMOTION.fen} dests={PROMOTION.dests} />
{/snippet}

{#snippet message()}
	<Toaster duration={Number.POSITIVE_INFINITY} />
{/snippet}

{#snippet commands()}
	<ActionCenterDemo run={fn()} />
{/snippet}

<!-- Verifies: NFR-A11Y-05, FR-ACC-06 -->
<Story
	name="Today, phone"
	globals={phone}
	beforeEach={withPlan(BEGUN)}
	template={planOfToday}
	play={playPlan}
/>
<Story
	name="Today, desktop"
	globals={desktop}
	beforeEach={withPlan(BEGUN)}
	template={planOfToday}
	play={playPlan}
/>
<Story
	name="Today without puzzles, phone"
	globals={phone}
	beforeEach={withPlan(needingPack(FIRST), { empty: true, latest: null })}
	template={planOfToday}
	play={playPlan}
/>
<Story name="Welcome, phone" globals={phone} template={firstStart} />
<Story name="Welcome, desktop" globals={desktop} template={firstStart} />
<Story name="First names, phone" globals={phone} template={firstStart} play={() => playFirstStart(1)} />
<Story name="First names, desktop" globals={desktop} template={firstStart} play={() => playFirstStart(1)} />
<Story name="First goals, phone" globals={phone} template={firstStart} play={() => playFirstStart(2)} />
<Story name="First goals, desktop" globals={desktop} template={firstStart} play={() => playFirstStart(2)} />
<Story name="Result of a task, phone" globals={phone} template={taskDone} />
<Story name="Result of a task, desktop" globals={desktop} template={taskDone} />
<Story name="Games, phone" globals={phone} template={list} play={playList} />
<Story name="Games, desktop" globals={desktop} template={list} play={playList} />
<Story name="Time menu, phone" globals={phone} args={{ from: readTimes }} template={list} play={playTimes} />
<Story
	name="Time menu, desktop"
	globals={desktop}
	args={{ from: readTimes }}
	template={list}
	play={playTimes}
/>
<Story
	name="Analysis, phone"
	globals={phone}
	beforeEach={inAnalysis}
	template={analysis}
	play={playAnalysis}
/>
<Story
	name="Analysis, desktop"
	globals={desktop}
	beforeEach={inAnalysis}
	template={analysis}
	play={playAnalysis}
/>
<Story
	name="Review, phone"
	globals={phone}
	beforeEach={opening(false)}
	template={reviewed}
	play={playAnalysis}
/>
<Story
	name="Review, desktop"
	globals={desktop}
	beforeEach={opening(false)}
	template={reviewed}
	play={playAnalysis}
/>
<Story
	name="Recap, phone"
	globals={phone}
	beforeEach={opening(true)}
	template={reviewed}
	play={async () => void (await opened())}
/>
<Story
	name="Recap, desktop"
	globals={desktop}
	beforeEach={opening(true)}
	template={reviewed}
	play={async () => void (await opened())}
/>
<Story
	name="Analysis without a game, phone"
	globals={phone}
	beforeEach={() => mockAnalysis()}
	template={beginning}
	play={playAnalysis}
/>
<Story
	name="Analysis without a game, desktop"
	globals={desktop}
	beforeEach={() => mockAnalysis()}
	template={beginning}
	play={playAnalysis}
/>
<Story
	name="Set up a position, phone"
	globals={phone}
	beforeEach={inAnalysis}
	template={analysis}
	play={playSetup}
/>
<Story name="Puzzle, phone" globals={phone} beforeEach={withPuzzle} template={puzzle} play={playPuzzle} />
<Story
	name="Themes of puzzles, phone"
	globals={phone}
	beforeEach={withPuzzle}
	template={puzzle}
	play={playTab(1, '[role=checkbox]')}
/>
<Story
	name="Progress at puzzles, phone"
	globals={phone}
	beforeEach={withPuzzle}
	template={puzzle}
	play={playTab(2, '[data-slot=rating-chart]')}
/>
<Story name="Task, phone" globals={phone} beforeEach={withPuzzle} template={solvingTask} />
<Story name="Task, desktop" globals={desktop} beforeEach={withPuzzle} template={solvingTask} />
<Story
	name="No puzzles yet, phone"
	globals={phone}
	beforeEach={withoutPuzzles}
	template={noPuzzles}
	play={playEmpty}
/>
<Story name="Puzzle, desktop" globals={desktop} beforeEach={withPuzzle} template={puzzle} play={playPuzzle} />
<Story
	name="Themes of puzzles, desktop"
	globals={desktop}
	beforeEach={withPuzzle}
	template={puzzle}
	play={playTab(1, '[role=checkbox]')}
/>
<Story
	name="Progress at puzzles, desktop"
	globals={desktop}
	beforeEach={withPuzzle}
	template={puzzle}
	play={playTab(2, '[data-slot=rating-chart]')}
/>
<Story
	name="No puzzles yet, desktop"
	globals={desktop}
	beforeEach={withoutPuzzles}
	template={noPuzzles}
	play={playEmpty}
/>
<Story
	name="Own mistake, phone"
	globals={phone}
	beforeEach={withMistake}
	template={mistake}
	play={playMistake}
/>
<Story
	name="Own mistake, desktop"
	globals={desktop}
	beforeEach={withMistake}
	template={mistake}
	play={playMistake}
/>
<Story
	name="No own mistakes yet, phone"
	globals={phone}
	beforeEach={withoutMistakes}
	template={noPuzzles}
	play={playEmpty}
/>
<Story
	name="No own mistakes yet, desktop"
	globals={desktop}
	beforeEach={withoutMistakes}
	template={noPuzzles}
	play={playEmpty}
/>
<Story name="Choice of a rush, phone" globals={phone} beforeEach={withRush(undefined)} template={rushing} />
<Story name="Rush, phone" globals={phone} beforeEach={withRush(RUNNING)} template={rushing} />
<Story name="Rush, over, phone" globals={phone} beforeEach={withRush(OVER)} template={rushing} />
<Story
	name="Choice of a rush, desktop"
	globals={desktop}
	beforeEach={withRush(undefined)}
	template={rushing}
/>
<Story name="Rush, desktop" globals={desktop} beforeEach={withRush(RUNNING)} template={rushing} />
<Story name="Rush, over, desktop" globals={desktop} beforeEach={withRush(OVER)} template={rushing} />
<Story name="Settings, phone" globals={phone} template={settings} />
<Story name="Settings, desktop" globals={desktop} template={settings} />
<Story name="Index of Settings, phone" globals={phone} beforeEach={mockSettings}>
	<SettingsDemo />
</Story>
<Story name="Index of Settings, desktop" globals={desktop} beforeEach={mockSettings}>
	<SettingsDemo />
</Story>
<Story name="Section of Settings, phone" globals={phone} beforeEach={mockSettings}>
	<SettingsDemo start="/settings/network" />
</Story>
<Story name="Section of Settings, desktop" globals={desktop} beforeEach={mockSettings}>
	<SettingsDemo start="/settings/network" />
</Story>
<Story name="Analyze deeper, phone" globals={phone} play={() => animationsSettled(document.body)}>
	<ReviewDialog open {...DEEPER} choices={DEEP_CHOICES} onstart={fn()} />
</Story>
<Story name="Analyze deeper, desktop" globals={desktop} play={() => animationsSettled(document.body)}>
	<ReviewDialog open {...DEEPER} choices={DEEP_CHOICES} onstart={fn()} />
</Story>
<Story name="Analyze many games, phone" globals={phone} play={() => animationsSettled(document.body)}>
	<ReviewDialog open {...MANY} choices={MANY_CHOICES} onstart={fn()} />
</Story>
<Story name="Help, phone" globals={phone} play={() => animationsSettled(document.body)}>
	<HelpDialog topic="moves" {...HELP} />
</Story>
<Story name="Privacy, phone" globals={phone} play={() => animationsSettled(document.body)}>
	<HelpDialog topic="privacy" {...HELP} />
</Story>
<Story name="Help, desktop" globals={desktop} play={() => animationsSettled(document.body)}>
	<HelpDialog topic="moves" {...HELP} />
</Story>
<Story name="Report a problem, phone" globals={phone} play={() => animationsSettled(document.body)}>
	<ReportDialog open parts={REPORT} isSaved onsave={fn()} onwrite={fn()} onclose={fn()} />
</Story>
<Story name="Licences, phone" globals={phone} play={playLicences}>
	<LicencesDialog open licences={LICENCES} />
</Story>
<Story name="Licences, desktop" globals={desktop} play={playLicences}>
	<LicencesDialog open licences={LICENCES} />
</Story>
<Story name="Keyboard shortcuts, phone" globals={phone} beforeEach={mockSettings} play={playRefusedShortcut}>
	<SettingsDemo start="/settings/shortcuts" />
</Story>
<Story
	name="Keyboard shortcuts, desktop"
	globals={desktop}
	beforeEach={mockSettings}
	play={playRefusedShortcut}
>
	<SettingsDemo start="/settings/shortcuts" />
</Story>
<Story name="Background and network, phone" globals={phone} template={background} />
<Story name="Jobs, phone" globals={phone} template={jobs} play={async () => void (await opened())} />
<Story name="Jobs, desktop" globals={desktop} template={jobs} play={async () => void (await opened())} />
<Story
	name="Edit account, phone"
	globals={phone}
	template={account}
	play={async () => void (await opened())}
/>
<Story name="Recovery, phone" globals={phone} template={recovery} />
<Story name="Recovery, desktop" globals={desktop} template={recovery} />
<Story name="Restore, phone" globals={phone} template={restore} play={async () => void (await opened())} />
<Story
	name="Delete all data, phone"
	globals={phone}
	template={erase}
	play={async () => void (await opened())}
/>
<Story name="Move, phone" globals={phone} template={move} play={async () => void (await opened())} />
<Story name="Getting ready, phone" globals={phone} template={preparing} />
<Story name="Import, phone" globals={phone} template={choose} play={async () => void (await opened())} />
<Story
	name="Import counted, phone"
	globals={phone}
	template={counted}
	play={async () => void (await opened())}
/>
<Story
	name="Import counted, desktop"
	globals={desktop}
	template={counted}
	play={async () => void (await opened())}
/>
<Story
	name="Importing, tablet"
	globals={tablet}
	template={importing}
	play={async () => void (await opened())}
/>
<Story
	name="Import finished, phone"
	globals={phone}
	template={finished}
	play={async () => void (await opened())}
/>
<Story
	name="Import finished, desktop"
	globals={desktop}
	template={finished}
	play={async () => void (await opened())}
/>
<Story
	name="Details of a sync, phone"
	globals={phone}
	template={synced}
	play={async () => void (await opened())}
/>
<Story name="Promotion, phone" globals={phone} template={promotion} play={playPromotion} />
<!-- Its text is the story's own, and it checks sizes at 200%. -->
<Story name="Message, phone" tags={['!screen']} globals={phone} template={message} play={playMessage} />
<Story name="Command palette, phone" globals={phone} template={commands} play={playPalette} />
<Story name="Command palette, desktop" globals={desktop} template={commands} play={playPalette} />
<Story name="Shortcuts, phone" globals={phone} template={commands} play={playShortcuts} />
<Story name="Shortcuts, desktop" globals={desktop} template={commands} play={playShortcuts} />
