import type { Channel } from '@tauri-apps/api/core';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { GAME, GAME_STUDY, REVIEW } from '../../stories/reviewed-game.ts';
import { EMPTY } from '../../stories/studies.ts';
import { Review, type Report } from './review.svelte.ts';

// What these modules read when they are loaded.
vi.hoisted(() => {
	vi.stubGlobal('window', globalThis);
	vi.stubGlobal('localStorage', { getItem: () => null });
});

afterEach(clearMocks);

/** Rust, which answers when it is told to. */
function rust() {
	const asked: {
		id: number;
		answer: (revision: number, study?: typeof GAME_STUDY) => void;
		fail: () => void;
	}[] = [];
	mockIPC((command, args) => {
		if (command !== 'open_review') return null;
		const { id } = args as { id: number };
		return new Promise((resolve, reject) => {
			const mine = id === 2 ? { mySide: 'black', outcome: 'won' } : { mySide: 'white', outcome: 'lost' };
			const game = { ...GAME, id, ...mine };
			asked.push({
				id,
				answer: (revision, study = GAME_STUDY) => resolve({ game, study: { ...study, revision } }),
				fail: () => reject({ kind: 'library', message: 'The library is busy.' })
			});
		});
	});
	return asked;
}

const settled = () => new Promise((resolve) => setTimeout(resolve));
const [first, second, third] = [1, 2, 3].map((id) => ({ ...GAME, id })) as [
	typeof GAME,
	typeof GAME,
	typeof GAME
];

async function openAt30() {
	const asked = rust();
	const review = new Review();
	void review.open(first);
	await settled();
	asked[0]!.answer(1);
	await settled();
	review.goTo(30);
	return { asked, review };
}

// Verifies: FR-REV-09
it('stays at its move when the same game is opened again', async () => {
	const { asked, review } = await openAt30();
	void review.open(first);
	await settled();
	expect(review.isOpen).toBe(true);
	asked[1]!.answer(2);
	await settled();
	expect(review.ply).toBe(30);
});

it('opens another game at its start and from the side of the player, also after two presses', async () => {
	const { asked, review } = await openAt30();
	void review.open(second);
	await settled();
	void review.open(second);
	await settled();
	expect(review.isOpen).toBe(false);
	asked[1]!.answer(2);
	await settled();
	asked[2]!.answer(3);
	await settled();
	expect([review.isOpen, review.ply, review.board.orientation]).toEqual([true, 0, 'b']);
});

it('opens a game at its start when a newer answer about it came first', async () => {
	const { asked, review } = await openAt30();
	void review.open(second);
	await settled();
	review.board.take({ ...GAME_STUDY, revision: 9 }, review.board.at);
	asked[1]!.answer(8);
	await settled();
	expect([review.ply, review.board.study.revision]).toEqual([0, 9]);
});

it('asks for one game after another, and only for the last of those that wait', async () => {
	const asked = rust();
	const review = new Review();
	for (const game of [first, second, third]) void review.open(game);
	await settled();
	expect(asked.map(({ id }) => id)).toEqual([3]);
	void review.open(first);
	await settled();
	expect(asked).toHaveLength(1);
	asked[0]!.fail();
	await settled();
	expect(asked.map(({ id }) => id)).toEqual([3, 1]);
	asked[1]!.answer(1);
	await settled();
	expect([review.game?.id, review.isOpen, review.error]).toEqual([1, true, null]);
});

// Verifies: FR-REV-22
it('shows no recap of a game without moves', async () => {
	const asked = rust();
	const review = new Review();
	void review.open(first);
	await settled();
	asked[0]!.answer(1, EMPTY);
	await settled();
	expect([review.isOpen, review.isRecapOpen]).toEqual([true, false]);
});

// Verifies: FR-REV-22
it('shows the recap when a game is opened, and not again while that game stays open', async () => {
	const asked = rust();
	const review = new Review();
	const answer = async (revision: number) => {
		await settled();
		asked.at(-1)!.answer(revision);
		await settled();
	};
	void review.open(first);
	expect(review.isRecapOpen).toBe(false);
	await answer(1);
	expect(review.isRecapOpen).toBe(true);
	review.isRecapOpen = false;
	void review.open(first);
	await answer(2);
	expect(review.isRecapOpen).toBe(false);
	void review.open(second);
	await answer(3);
	expect(review.isRecapOpen).toBe(true);
	// The player went back to the list without a look at the review.
	void review.open(second);
	await answer(4);
	expect(review.isRecapOpen).toBe(true);
});

// Verifies: FR-REV-25
describe('the way back to the last review', () => {
	/** Rust with this game as the last one. Opening one waits until it is told to answer. */
	function library(last: typeof GAME | null) {
		const rust = { last, asked: [] as number[], answer: () => {} };
		mockIPC((command, args) => {
			if (command === 'last_review') return rust.last;
			if (command !== 'open_review') return null;
			const { id } = args as { id: number };
			rust.asked.push(id);
			return new Promise((resolve) => {
				const study = { ...GAME_STUDY, revision: rust.asked.length };
				rust.answer = () => resolve({ game: { ...GAME, id }, study });
			});
		});
		return rust;
	}

	it('opens the last game after a restart, without its recap', async () => {
		const rust = library(first);
		const review = new Review();
		void review.resume();
		await settled();
		rust.answer();
		await settled();
		expect([review.game?.id, review.isOpen, review.isRecapOpen]).toEqual([1, true, false]);
	});

	it('leaves the game that is open, or is being opened, as it is', async () => {
		const rust = library(second);
		const review = new Review();
		void review.open(first);
		void review.resume();
		await settled();
		rust.last = first;
		rust.answer();
		await settled();
		review.goTo(30);
		await review.resume();
		expect([rust.asked, review.game?.id, review.ply]).toEqual([[1], 1, 30]);
	});

	it('has nothing to show before the first review and after its game was deleted', async () => {
		const rust = library(null);
		const review = new Review();
		await review.resume();
		expect([review.isEmpty, review.game]).toEqual([true, null]);
		void review.open(first);
		await settled();
		rust.answer();
		await settled();
		expect(review.game?.id).toBe(1);
		await review.resume();
		expect([review.isEmpty, review.game]).toEqual([true, null]);
		// The deletion is undone.
		rust.last = first;
		void review.resume();
		await settled();
		rust.answer();
		await settled();
		expect([review.isEmpty, review.game?.id]).toEqual([false, 1]);
	});

	it('opens a game again that got more moves, at the same move', async () => {
		const rust = library(first);
		const review = new Review();
		void review.open(first);
		await settled();
		rust.answer();
		await settled();
		review.goTo(30);
		rust.last = { ...first, moves: first.moves + 1 };
		void review.resume();
		await settled();
		rust.answer();
		await settled();
		expect([rust.asked, review.ply, review.isRecapOpen]).toEqual([[1, 1], 30, true]);
	});

	it('keeps the open game when the last one can’t be read', async () => {
		const rust = library(first);
		const review = new Review();
		void review.open(first);
		await settled();
		rust.answer();
		await settled();
		mockIPC(() => Promise.reject({ kind: 'library', message: 'The library is busy.' }));
		await review.resume();
		expect([review.game?.id, review.error]).toEqual([1, null]);
	});

	it('comes back to the last game, not to one that could not be opened', async () => {
		library(first);
		mockIPC((command) => {
			if (command === 'last_review') return first;
			return Promise.reject({ kind: 'library', message: 'The library is busy.' });
		});
		const review = new Review();
		await review.open(second);
		await review.resume();
		expect([review.game?.id, review.error]).toEqual([2, 'The library is busy.']);
		review.leave();
		const rust = library(first);
		void review.resume();
		await settled();
		rust.answer();
		await settled();
		expect([review.game?.id, review.error]).toEqual([1, null]);
	});

	it('says why the last game can’t be read, and asks again the next time', async () => {
		const review = new Review();
		mockIPC(() => Promise.reject({ kind: 'library', message: 'The library is busy.' }));
		await review.resume();
		expect(review.error).toBe('The library is busy.');
		library(null);
		await review.resume();
		expect([review.error, review.isEmpty]).toEqual([null, true]);
	});
});

describe('moves beside the game', () => {
	/** A game with its review. Rust adds each move that is played, or fails. */
	async function reviewed(report: Report = REVIEW) {
		let study = { ...GAME_STUDY, revision: 1 };
		const rust = { fails: false };
		mockIPC((command, args) => {
			if (command === 'watch_review') (args as { events: Channel<Report> }).events.onmessage(report);
			if (command === 'open_review') return { game: GAME, study };
			if (command !== 'change_study') return null;
			if (rust.fails) throw { kind: 'study', message: 'That move is not legal here.' };
			const { at, change } = args as { at: number; change: { uciOrSan: string } };
			study = { ...study, revision: study.revision + 1 };
			const known = study.moves.find(({ parent, uci }) => parent === at && uci === change.uciOrSan);
			if (known) return { kind: 'changed', study, at: known.id, hasCutLines: false };
			const id = study.moves.length;
			const played = { ...study.moves[at]!, id, parent: at, children: [], uci: change.uciOrSan };
			const before = study.moves.map((move) =>
				move.id === at ? { ...move, children: [...move.children, id] } : move
			);
			study = { ...study, moves: [...before, played] };
			return { kind: 'changed', study, at: id, hasCutLines: false };
		});
		const review = new Review();
		await review.watch();
		await review.open(GAME);
		return { review, rust };
	}

	// Verifies: FR-REV-09, FR-REV-23
	it('leads back to the move of the game from the best one, and from a line that goes on from it', async () => {
		const { review } = await reviewed();
		review.goTo(21);
		await review.showBest();
		expect([review.ply, review.isInGame, review.insteadOf]).toEqual([20, false, 21]);
		review.backToGame();
		expect([review.ply, review.isInGame]).toEqual([21, true]);

		await review.showBest();
		await review.board.play('f6f5');
		expect(review.insteadOf).toBeNull();
		review.backToGame();
		expect([review.ply, review.isInGame]).toEqual([21, true]);
	});

	// Verifies: FR-REV-09
	it('leads back to the move that another line began at', async () => {
		const { review } = await reviewed();
		review.goTo(21);
		await review.board.play('g6g5');
		review.backToGame();
		expect([review.ply, review.isInGame]).toEqual([21, true]);
	});

	// Verifies: FR-REV-09
	it('leads back from the best move after the last one of the game', async () => {
		// As if White had resigned after 10... Qd7.
		const last = 20;
		const { review } = await reviewed({
			...REVIEW,
			of: last + 1,
			positions: REVIEW.positions.slice(0, last + 1)
		});
		review.goTo(last);
		await review.board.play(REVIEW.positions[last]!.lines[0]!.first);
		expect([review.kinds.get(review.board.current.id), review.insteadOf]).toEqual(['best', null]);
		review.backToGame();
		expect([review.ply, review.isInGame]).toEqual([last, true]);
	});

	// Verifies: FR-REV-23
	it('stays where it is when the best move could not be played', async () => {
		const { review, rust } = await reviewed();
		review.goTo(21);
		rust.fails = true;
		await expect(review.showBest()).rejects.toBeDefined();
		expect([review.ply, review.isInGame]).toEqual([21, true]);
	});
});

// Verifies: FR-REV-10
it('knows that the deep review is there which the player asked for, and only then', async () => {
	let tell: Channel<Report> | undefined;
	mockIPC((command, args) => {
		if (command === 'watch_review') tell = (args as { events: Channel<Report> }).events;
		return command === 'open_review' ? { game: GAME, study: GAME_STUDY } : null;
	});
	const review = new Review();
	await review.watch();
	await review.open(GAME);
	const deep = { kind: 'depth', value: 22 } as const;
	const other = { kind: 'seconds', value: 3 } as const;
	const reports: Partial<Report>[] = [
		{ queuedDeep: deep },
		// Cancelled.
		{},
		{ queuedDeep: deep },
		{ deep, pass: 'deep' },
		{ deep, pass: 'quick' },
		// Another one, which is cancelled too.
		{ deep, pass: 'deep', queuedDeep: other },
		{ deep, pass: 'deep' }
	];
	const deepened = reports.map((report) => {
		tell!.onmessage({ ...REVIEW, ...report });
		return review.deepened;
	});
	expect(deepened).toEqual([0, 0, 0, 1, 1, 1, 1]);
});
