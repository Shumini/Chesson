import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { toast } from 'svelte-sonner';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { backups } from './backups.svelte.ts';
import { recovery } from './recovery.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));
vi.mock('svelte-sonner', () => ({ toast: { success: vi.fn(), error: vi.fn(), warning: vi.fn() } }));

const contents = { madeAt: 0, appVersion: '0.1.0', games: 3 };
const offered = { id: 7, contents, gamesNow: 4 };
const same = { start: { kind: 'same' }, problem: null };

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
afterEach(() => {
	clearMocks();
	vi.clearAllMocks();
});

// Verifies: FR-DAT-03
it('says that a backup was saved, unless the player chose no file', async () => {
	answers = { back_up_now: false };
	await backups.save();
	expect(toast.success).not.toHaveBeenCalled();
	answers = { back_up_now: true };
	await backups.save();
	expect(toast.success).toHaveBeenCalledWith('Backup saved.');
	answers = { back_up_now: new Error('The disk is full') };
	await backups.save();
	expect(backups.error).toContain('The disk is full');
	expect(backups.isSaving).toBe(false);
});

// Verifies: FR-DAT-04
it('restores only the backup that the player looks at', async () => {
	await backups.restore();
	expect(asked).toEqual([]);

	// No file chosen.
	await backups.choose();
	expect(backups.offered).toBeNull();
	answers = { choose_backup: offered, restore_backup: new Error('The disk is full') };
	await backups.choose();
	expect(backups.offered).toEqual(offered);
	await backups.restore();
	expect(asked.at(-1)).toEqual(['restore_backup', { id: 7 }]);
	expect(backups.restoreError).toContain('The disk is full');

	answers = {};
	const restoring = backups.restore();
	expect(backups.restoreError).toBeNull();
	// The app is about to end, so the window stays.
	backups.close();
	expect(backups.offered).toEqual(offered);
	await restoring;
	expect(backups.isRestoring).toBe(true);
});

// Verifies: FR-DAT-04
it('tells once the app has started again what became of the backup', async () => {
	const told = async (start: unknown) => {
		vi.clearAllMocks();
		answers = { library_state: { ...same, start } };
		await recovery.load();
		recovery.tell();
	};
	await told({ kind: 'same' });
	expect(toast.success).not.toHaveBeenCalled();
	expect(toast.error).not.toHaveBeenCalled();
	await told({ kind: 'replaced' });
	expect(toast.success).toHaveBeenCalledWith('Your backup was restored.');
	await told({ kind: 'inUse' });
	expect(toast.error).toHaveBeenCalledOnce();
	await told({ kind: 'failed', reason: 'Permission denied' });
	expect(toast.error).toHaveBeenCalledWith(expect.stringContaining('Permission denied'), expect.anything());
});

// Verifies: FR-DAT-06
it('tells once the app has started again whether everything was deleted', async () => {
	const told = async (start: unknown) => {
		answers = { library_state: { ...same, start } };
		await recovery.load();
		recovery.tell();
	};
	await told({ kind: 'erased', left: [] });
	expect(toast.success).toHaveBeenCalledWith('All your data was deleted.');
	expect(toast.warning).not.toHaveBeenCalled();
	await told({ kind: 'erased', left: ['/logs', '/cache'] });
	expect(toast.warning).toHaveBeenCalledWith(expect.stringContaining('/logs and /cache'), expect.anything());
	await told({ kind: 'notErased', reason: 'Permission denied' });
	expect(toast.error).toHaveBeenCalledWith(expect.stringContaining('Permission denied'), expect.anything());
	expect(toast.success).toHaveBeenCalledOnce();
});

// Verifies: FR-DAT-09
it('waits while the library moves, and then tells what became of it', async () => {
	const reload = vi.fn();
	vi.stubGlobal('location', { reload });
	const moved = { ...same, start: { kind: 'moved', left: null } };
	answers = { library_state: { ...same, start: { kind: 'preparing' } }, check_library: moved };
	await recovery.load();
	expect(recovery.isPreparing).toBe(true);
	await recovery.waitUntilReady();
	expect(recovery.isPreparing).toBe(false);
	expect(reload).toHaveBeenCalledOnce();
	recovery.tell();
	expect(toast.success).toHaveBeenCalledWith('Your library was moved.');

	answers = { library_state: { ...same, start: { kind: 'moved', left: '/old/library.sqlite' } } };
	await recovery.load();
	recovery.tell();
	expect(toast.warning).toHaveBeenCalledWith(
		expect.stringContaining('/old/library.sqlite'),
		expect.anything()
	);
	answers = { library_state: { ...same, start: { kind: 'notMoved', reason: 'The disk is full' } } };
	await recovery.load();
	recovery.tell();
	expect(toast.error).toHaveBeenCalledWith(expect.stringContaining('The disk is full'), expect.anything());
});

// Verifies: NFR-REL-08
it('shows a problem that is found while the app runs, and goes on once the library is back', async () => {
	const reload = vi.fn();
	vi.stubGlobal('location', { reload });
	answers = { library_state: same };
	await recovery.load();
	expect(recovery.problem).toBeNull();
	const problem = { kind: 'damaged', reason: 'The library is damaged', movedTo: null, latest: null };
	answers = { check_library: { ...same, problem }, library_state: { ...same, problem }, rescue_games: 12 };
	await recovery.check();
	expect(recovery.problem).toEqual(problem);
	await recovery.rescue();
	expect(recovery.rescued).toBe(12);
	await recovery.retry();
	expect(reload).not.toHaveBeenCalled();
	answers = { library_state: same };
	await recovery.retry();
	expect(reload).toHaveBeenCalledOnce();
	answers = { start_with_empty_library: new Error('The disk is full') };
	await recovery.startEmpty();
	expect(recovery.error).toContain('The disk is full');
	expect(recovery.isStarting).toBe(false);
});
