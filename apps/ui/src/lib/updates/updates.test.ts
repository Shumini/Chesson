import type { Channel } from '@tauri-apps/api/core';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { allNews, isNewer, newsSince } from './news.ts';
import { updates, type UpdateState } from './updates.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));

const NONE: UpdateState = {
	isPossible: true,
	needsPermission: false,
	automatic: true,
	channel: 'beta',
	stage: { kind: 'none' },
	lookedAt: null,
	problem: null,
	failed: null,
	newsSince: null
};

let asked: [string, unknown][];
let tell: (state: UpdateState) => void;
let failure: Error | null;
let isReady: boolean;

beforeEach(() => {
	asked = [];
	failure = null;
	isReady = true;
	mockIPC((command, args) => {
		if (command === 'watch_updates') {
			const { events } = args as { events: Channel<UpdateState> };
			tell = (state) => events.onmessage(state);
			return null;
		}
		asked.push([command, args]);
		if (failure) throw failure;
		return command === 'restart_to_update' ? isReady : null;
	});
});
afterEach(clearMocks);

// Verifies: FR-LIC-05, UF-15
it('knows which version is ready, and restarts once', async () => {
	await updates.watch();
	tell(NONE);
	expect(updates.ready).toBeNull();
	tell({ ...NONE, stage: { kind: 'ready', version: '0.2.0' } });
	expect(updates.ready).toBe('0.2.0');

	failure = new Error('The settings can’t be saved');
	await updates.restart();
	expect(updates.error).toContain('can’t be saved');
	failure = null;
	// It was taken back a moment ago.
	isReady = false;
	await updates.restart();
	expect(updates.isRestarting).toBe(false);
	isReady = true;
	const restarting = updates.restart();
	await updates.restart();
	await restarting;
	// The app is about to end.
	expect(updates.isRestarting).toBe(true);
	expect(asked.map(([command]) => command)).toEqual(Array(3).fill('restart_to_update'));
});

// Verifies: UF-15
it('lets the player go on after what is new, even if that can’t be noted', async () => {
	await updates.watch();
	tell({ ...NONE, newsSince: '0.1.0' });
	expect(updates.newsSince).toBe('0.1.0');
	failure = new Error('The settings can’t be saved');
	await updates.newsSeen();
	expect(updates.newsSince).toBeNull();
});

// Verifies: FR-LIC-06
it('only downloads without being asked for if the player wants that', async () => {
	await updates.setAutomatic(false);
	await updates.look();
	await updates.download();
	await updates.setChannel('stable');
	expect(asked).toEqual([
		['set_automatic_updates', { automatic: false }],
		['look_for_update', { download: false }],
		['look_for_update', { download: true }],
		['set_update_channel', { channel: 'stable' }]
	]);
});

it('compares versions by their numbers', () => {
	expect(isNewer('0.10.0', '0.9.1')).toBe(true);
	expect(isNewer('1.0.0', '0.9.9')).toBe(true);
	expect(isNewer('0.9.1', '0.10.0')).toBe(false);
	expect(isNewer('0.9.1', '0.9.1')).toBe(false);
});

// Verifies: FR-LIC-05
it('tells what is new in every version that was skipped', () => {
	const news = ['0.3.0', '0.2.0', '0.1.0'].map((version) => ({ version, changes: ['Better'] }));
	expect(newsSince('0.1.0', news).map(({ version }) => version)).toEqual(['0.3.0', '0.2.0']);
	expect(newsSince('0.3.0', news)).toEqual([]);
	const versions = allNews.map(({ version }) => version);
	expect(versions).toEqual([...versions].sort((a, b) => (isNewer(a, b) ? -1 : 1)));
	for (const { changes } of allNews) expect(changes.length).toBeGreaterThan(0);
});
