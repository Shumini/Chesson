import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { toast } from 'svelte-sonner';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { yourData } from './your-data.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));
vi.mock('svelte-sonner', () => ({ toast: { success: vi.fn(), info: vi.fn() } }));

/** What Rust answers next. An `Error` is thrown. */
let answer: unknown;
let asked: [string, unknown][];

beforeEach(() => {
	asked = [];
	mockIPC((command, args) => {
		asked.push([command, args]);
		if (answer instanceof Error) throw answer;
		return answer;
	});
});
afterEach(() => {
	clearMocks();
	vi.clearAllMocks();
});

// Verifies: FR-DAT-05
it('says what was saved', async () => {
	answer = 1156;
	await yourData.export('games');
	expect(asked).toEqual([['export_data', { what: 'games' }]]);
	expect(toast.success).toHaveBeenLastCalledWith('1,156 games saved.');
	await yourData.export('gameStatistics');
	expect(toast.success).toHaveBeenLastCalledWith('Statistics of 1,156 games saved.');
	answer = 1;
	await yourData.export('puzzleStatistics');
	expect(toast.success).toHaveBeenLastCalledWith('1 puzzle attempt saved.');
	await yourData.export('everything');
	expect(toast.success).toHaveBeenLastCalledWith('All your data was saved.');
	expect(toast.info).not.toHaveBeenCalled();
});

it('says that there is nothing to save, unless the player chose no file', async () => {
	answer = null;
	await yourData.export('games');
	expect(toast.info).not.toHaveBeenCalled();
	answer = 0;
	await yourData.export('puzzleStatistics');
	expect(toast.info).toHaveBeenLastCalledWith(expect.stringContaining('puzzle'));
	await yourData.export('gameStatistics');
	expect(toast.info).toHaveBeenLastCalledWith(expect.stringContaining('games'));
	expect(toast.success).not.toHaveBeenCalled();
	answer = new Error('The disk is full');
	await yourData.export('games');
	expect(yourData.exportError).toContain('The disk is full');
	expect(yourData.exporting).toBeNull();
});

// Verifies: FR-DAT-06
it('leaves the token only once the player knows about it', async () => {
	yourData.ask();
	answer = { kind: 'tokenStays', reason: 'It is locked.' };
	await yourData.erase(true);
	expect(asked).toEqual([['erase_everything', { keepBackups: true, leaveToken: false }]]);
	expect(yourData.tokenStays).toBe('It is locked.');
	expect(yourData.isErasing).toBe(false);

	// Whoever closes the window and comes back is asked again.
	yourData.close();
	yourData.ask();
	expect(yourData.tokenStays).toBeNull();
	await yourData.erase(true);

	answer = new Error('The disk is full');
	await yourData.erase(false);
	expect(asked.at(-1)).toEqual(['erase_everything', { keepBackups: false, leaveToken: true }]);
	expect(yourData.eraseError).toContain('The disk is full');

	answer = { kind: 'restarting' };
	await yourData.erase(false);
	// The app is about to end, so the window stays.
	yourData.close();
	expect(yourData.isAsking).toBe(true);
	expect(yourData.eraseError).toBeNull();
});
