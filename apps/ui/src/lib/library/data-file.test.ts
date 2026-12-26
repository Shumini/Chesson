import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { data } from './data-file.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));

/** Answers of Rust by command. An `Error` is thrown. */
let answers: Record<string, unknown>;
let asked: [string, unknown][];

beforeEach(() => {
	answers = {};
	asked = [];
	mockIPC((command, args) => {
		asked.push([command, args]);
		const answer = answers[command];
		if (answer instanceof Error) throw answer;
		return answer ?? null;
	});
});
afterEach(clearMocks);

// Verifies: FR-DAT-09
it('moves the library only to the folder that the player looks at', async () => {
	await data.move();
	expect(asked).toEqual([]);
	// No folder chosen.
	await data.chooseFolder();
	expect(data.offered).toBeNull();
	answers = { choose_library_folder: new Error('This folder is on another computer') };
	await data.chooseFolder();
	expect(data.error).toContain('another computer');

	const offered = { id: 3, path: '/Volumes/Chess', isSynced: false };
	answers = { choose_library_folder: offered, move_library: new Error('The disk is full') };
	await data.chooseFolder();
	expect(data.offered).toEqual(offered);
	expect(data.error).toBeNull();
	await data.move();
	expect(asked.at(-1)).toEqual(['move_library', { id: 3 }]);
	expect(data.moveError).toContain('The disk is full');

	answers = {};
	const moving = data.move();
	expect(data.moveError).toBeNull();
	// The app is about to end, so the window stays.
	data.closeOffer();
	expect(data.offered).toEqual(offered);
	await moving;
	expect(data.isMoving).toBe(true);
});
