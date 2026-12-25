import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { GAME, GAME_STUDY } from '../../stories/reviewed-game.ts';
import { openAt, openFromList } from './open.ts';
import { review } from './review.svelte.ts';

const goto = vi.hoisted(() => {
	// What these modules read when they are loaded.
	vi.stubGlobal('window', globalThis);
	vi.stubGlobal('localStorage', { getItem: () => null });
	return vi.fn();
});
vi.mock('$app/navigation', () => ({ goto }));

afterEach(clearMocks);

// Verifies: UF-06
it('shows a move of a game, also if its recap was still open', async () => {
	mockIPC((command) => (command === 'open_review' ? { game: GAME, study: GAME_STUDY } : null));
	await openFromList(GAME);
	await vi.waitFor(() => expect(review.isRecapOpen).toBe(true));
	await openAt(GAME, 15);
	expect([review.isRecapOpen, review.ply]).toEqual([false, 15]);
	expect(goto).toHaveBeenLastCalledWith('/review');
});
