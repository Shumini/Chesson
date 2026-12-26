import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { destinations } from '#lib/shell/navigation.ts';
import { report } from './help.svelte.ts';
import { topicOf, topics } from './topics.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));

afterEach(clearMocks);

// Verifies: NFR-USE-08
describe('the help', () => {
	it('has a page for every screen', () => {
		for (const { id, href } of destinations) {
			expect(topicOf(href)).toBe(id);
			expect(topics.find((topic) => topic.id === id)?.paragraphs).not.toHaveLength(0);
		}
		expect(topicOf('/settings/network')).toBe('settings');
	});
});

// Verifies: FR-APP-13
describe('the report of a problem', () => {
	const calls: string[] = [];
	const answer = (saves: boolean) => {
		calls.length = 0;
		mockIPC((command, args) => {
			calls.push(command);
			if (command === 'engine_name') throw new Error('The engine could not be started.');
			if (command === 'look_at_report')
				return { parts: [{ name: 'versions.txt', text: (args as { engine: string }).engine }] };
			if (command === 'save_report') return saves;
			return null;
		});
	};

	it('is put together without an engine, and nothing is saved by looking at it', async () => {
		answer(false);
		await report.open();
		expect(report.parts?.[0]?.text).toContain('The engine could not be started.');
		report.close();
		expect(calls).toEqual(['engine_name', 'look_at_report']);
	});

	it('is saved only if the player chooses a file', async () => {
		answer(false);
		await report.open();
		await report.save();
		expect(report.isSaved).toBe(false);
		answer(true);
		await report.save();
		expect(report.isSaved).toBe(true);
	});
});
