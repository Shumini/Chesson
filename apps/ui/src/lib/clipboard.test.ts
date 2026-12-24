import { beforeEach, expect, test, vi } from 'vitest';
import { copyText } from './clipboard.ts';

const { copy, toast } = vi.hoisted(() => ({
	copy: vi.fn<(text: string) => Promise<null>>(),
	toast: { success: vi.fn<(text: string) => void>(), error: vi.fn<(text: string) => void>() }
}));
vi.mock('#lib/bindings.ts', () => ({ commands: { copyText: copy } }));
vi.mock('svelte-sonner', () => ({ toast }));

beforeEach(() => {
	vi.clearAllMocks();
	copy.mockResolvedValue(null);
});

test('says that the text was copied', async () => {
	await copyText(async () => '1. e4', 'Copied.', 'Not copied.');
	expect(copy).toHaveBeenCalledWith('1. e4');
	expect(toast.success).toHaveBeenCalledWith('Copied.');
	expect(toast.error).not.toHaveBeenCalled();
});

test('says so when the system refuses, or when there is no text to copy', async () => {
	copy.mockRejectedValueOnce({ kind: 'internal', message: 'The clipboard is in use.' });
	await copyText(async () => '1. e4', 'Copied.', 'Not copied.');
	await copyText(() => Promise.reject(new Error('no game')), 'Copied.', 'Not copied.');
	expect(toast.error.mock.calls).toEqual([['Not copied.'], ['Not copied.']]);
	expect(toast.success).not.toHaveBeenCalled();
	expect(copy).toHaveBeenCalledOnce();
});
