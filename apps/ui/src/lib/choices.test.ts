import { beforeEach, expect, it, vi } from 'vitest';
import type { ChoiceDto } from '#lib/bindings.ts';

const choices = vi.hoisted(() => vi.fn<() => Promise<ChoiceDto[]>>());
const keepChoice = vi.hoisted(() => vi.fn<(name: string, value: string) => Promise<null>>());
vi.mock('#lib/bindings.ts', () => ({ commands: { choices, keepChoice } }));

beforeEach(() => {
	vi.resetModules();
	choices.mockReset().mockResolvedValue([{ name: 'textSize', value: '125' }]);
	keepChoice.mockReset().mockResolvedValue(null);
});

const number = (saved: unknown) => (typeof saved === 'number' ? saved : 100);

// Verifies: FR-APP-09
it('has what the library kept, whenever its module is loaded', async () => {
	const { Choice, loadChoices } = await import('./choices.svelte.ts');
	const before = new Choice('textSize', number);
	expect(before.current).toBe(100);
	await loadChoices();
	expect(before.current).toBe(125);
	expect(new Choice('textSize', number).current).toBe(125);
	expect(keepChoice).not.toHaveBeenCalled();
});

it('goes on without the library', async () => {
	choices.mockRejectedValue(new Error('damaged'));
	const { Choice, loadChoices } = await import('./choices.svelte.ts');
	await loadChoices();
	keepChoice.mockRejectedValue(new Error('damaged'));
	const choice = new Choice('textSize', number);
	choice.current = 150;
	await vi.waitFor(() => expect(keepChoice).toHaveBeenCalledOnce());
	expect(choice.current).toBe(150);
});

it('saves the newest last, however slow the library is', async () => {
	const { Choice } = await import('./choices.svelte.ts');
	const choice = new Choice('textSize', number);
	let finish = () => {};
	keepChoice.mockImplementationOnce(() => new Promise((resolve) => (finish = () => resolve(null))));
	for (const size of [110, 125, 150]) choice.current = size;
	expect(keepChoice.mock.calls).toEqual([['textSize', '110']]);
	finish();
	await vi.waitFor(() => expect(keepChoice).toHaveBeenCalledTimes(2));
	expect(keepChoice).toHaveBeenLastCalledWith('textSize', '150');

	choice.current = 175;
	await vi.waitFor(() => expect(keepChoice).toHaveBeenLastCalledWith('textSize', '175'));
});
