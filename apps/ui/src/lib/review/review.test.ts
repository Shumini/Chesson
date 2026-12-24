import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { GAME, GAME_STUDY } from '../../stories/reviewed-game.ts';
import { EMPTY } from '../../stories/studies.ts';
import { Review } from './review.svelte.ts';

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
			const game = { ...GAME, id, mySide: id === 2 ? 'black' : 'white' };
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
