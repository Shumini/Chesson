import { afterEach, describe, expect, it, vi } from 'vitest';
import { commands } from '#lib/bindings.ts';
import { about, matching, type Notice } from './about.svelte.ts';

const notice = (name: string, licence = 'MIT', authors = ''): Notice => ({
	name,
	version: '1.0.0',
	licence,
	authors,
	source: null,
	texts: [0]
});

describe('finding a licence', () => {
	const all = [notice('serde', 'MIT OR Apache-2.0', 'David Tolnay'), notice('Sounds', 'CC0-1.0')];

	it.each([
		['', ['serde', 'Sounds']],
		['  ', ['serde', 'Sounds']],
		['SER', ['serde']],
		['cc0', ['Sounds']],
		['tolnay apache', ['serde']],
		['tolnay cc0', []]
	])('finds by "%s"', (text, names) => {
		expect(matching(all, text).map(({ name }) => name)).toEqual(names);
	});
});

// Verifies: FR-APP-15
describe('what the app says about itself', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('still says its version when the engine does not start', async () => {
		vi.spyOn(commands, 'appInfo').mockResolvedValue({ version: '1.2.3', scoringVersion: 2 });
		vi.spyOn(commands, 'engineName').mockRejectedValue({ message: 'The engine could not be started: gone' });
		await about.load();
		expect(about.info).toEqual({ version: '1.2.3', scoringVersion: 2 });
		expect(about.engine).toBeNull();
		expect(about.error).toBe('The engine could not be started: gone');
	});

	it('names the page to open and not its address', async () => {
		const open = vi.spyOn(commands, 'openWebPage').mockResolvedValue(null);
		await about.openSourceCode();
		expect(open.mock.calls).toEqual([['sourceCode']]);
		expect(about.error).toBeNull();
	});

	it('reads the licences once, and again after an error', async () => {
		const read = vi
			.spyOn(commands, 'licences')
			.mockRejectedValueOnce({ message: 'The licences could not be read: gone' })
			.mockResolvedValue({ parts: [], packages: [], texts: [] });
		await about.loadLicences();
		expect(about.licencesError).toBe('The licences could not be read: gone');
		await about.loadLicences();
		await about.loadLicences();
		expect(about.licencesError).toBeNull();
		expect(about.licences).toEqual({ parts: [], packages: [], texts: [] });
		expect(read).toHaveBeenCalledTimes(2);
	});
});
