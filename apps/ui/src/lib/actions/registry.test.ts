import { expect, it, vi } from 'vitest';
import { ActionRegistry } from './registry.svelte.ts';

it('offers what the open screen offers, in the order of the catalogue', () => {
	const registry = new ActionRegistry();
	const leave = registry.add({ 'flip-board': { run: vi.fn() }, 'undo-move': { run: vi.fn() } });
	registry.add({ 'go-today': { run: vi.fn() } });
	expect(registry.available).toEqual(['go-today', 'undo-move', 'flip-board']);
	leave();
	expect(registry.available).toEqual(['go-today']);
});

it("keeps the next screen's action when the last one leaves", () => {
	const registry = new ActionRegistry();
	const [before, after] = [vi.fn(), vi.fn()];
	const leave = registry.add({ 'flip-board': { run: before } });
	registry.add({ 'flip-board': { run: after } });
	leave();
	registry.run('flip-board');
	expect(before).not.toHaveBeenCalled();
	expect(after).toHaveBeenCalledOnce();
});

it('runs nothing that is not possible now', () => {
	const registry = new ActionRegistry();
	const run = vi.fn();
	registry.add({ 'undo-move': { run, disabled: () => true } });
	expect(registry.available).toEqual(['undo-move']);
	expect(registry.enabled('undo-move')).toBe(false);
	registry.run('undo-move');
	registry.run('flip-board');
	expect(run).not.toHaveBeenCalled();
});
