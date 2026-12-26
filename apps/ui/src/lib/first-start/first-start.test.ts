import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { askFor, FirstStart, type Answers } from './first-start.svelte.ts';
import { NameCheck, type Answer } from './name-check.svelte.ts';

const { problems } = vi.hoisted(() => {
	vi.stubGlobal('window', globalThis);
	return { problems: [] as string[] };
});
vi.mock('svelte-sonner', () => ({ toast: { error: (problem: string) => problems.push(problem) } }));

beforeEach(() => {
	problems.length = 0;
	vi.useFakeTimers();
});
afterEach(() => {
	vi.useRealTimers();
	clearMocks();
});

// Verifies: UF-01
it('asks a site once the player stops typing, and forgets what they typed before', async () => {
	const answers: Record<string, (answer: Answer) => void> = {};
	const ask = vi.fn((_: string, name: string) => new Promise<Answer>((resolve) => (answers[name] = resolve)));
	const check = new NameCheck('lichess', ask);
	check.type('an');
	check.type(' anna ');
	expect(check.wanted).toBe('anna');
	await vi.runAllTimersAsync();
	expect(ask.mock.calls).toEqual([['lichess', 'anna']]);
	expect(check.asked).toBe('anna');

	check.type('annabel');
	await vi.runAllTimersAsync();
	answers['annabel']!({ kind: 'missing', reason: 'Nobody.' });
	answers['anna']!({ kind: 'found', name: 'Anna' });
	await vi.runAllTimersAsync();
	expect(check.answer).toEqual({ kind: 'missing', reason: 'Nobody.' });
	expect(check.wanted).toBeNull();

	check.type('ben');
	expect(check.answer).toBeNull();
	await vi.runAllTimersAsync();
	answers['ben']!({ kind: 'unknown', reason: 'Offline.' });
	await vi.runAllTimersAsync();
	expect(check.wanted, 'it is tried again later').toBe('ben');

	check.type('');
	await vi.runAllTimersAsync();
	expect(check.wanted).toBeNull();
	expect(ask).toHaveBeenCalledTimes(3);
});

it('waits for the newest answer about a name that was typed twice', async () => {
	const answers: ((answer: Answer) => void)[] = [];
	const check = new NameCheck('chesscom', () => new Promise((resolve) => answers.push(resolve)));
	for (const text of ['anna', 'annab', 'anna']) {
		check.type(text);
		if (text === 'anna') await vi.runAllTimersAsync();
	}
	// Rust gives up on the first request once the second one is there.
	answers[0]!({ kind: 'unknown', reason: 'Cancelled.' });
	await vi.runAllTimersAsync();
	expect([check.answer, check.asked]).toEqual([null, 'anna']);
	answers[1]!({ kind: 'found', name: 'Anna' });
	await vi.runAllTimersAsync();
	expect(check.answer).toEqual({ kind: 'found', name: 'Anna' });
});

// Verifies: UF-01
it('tells a name that nobody has from a site that is out of reach', async () => {
	mockIPC((_, args) => {
		const { name } = args as { name: string };
		if (name === 'anna') return 'Anna';
		throw { kind: name === 'nobody' ? 'invalidInput' : 'online', message: `No ${name}.` };
	});
	expect(await askFor('lichess', 'anna')).toEqual({ kind: 'found', name: 'Anna' });
	expect(await askFor('lichess', 'nobody')).toEqual({ kind: 'missing', reason: 'No nobody.' });
	expect(await askFor('lichess', 'ben')).toEqual({ kind: 'unknown', reason: 'No ben.' });
});

// Verifies: FR-APP-02, FR-APP-03
it('lets the player in at once and adds their accounts afterwards', async () => {
	const asked: string[] = [];
	let isFull = true;
	let adding = 0;
	mockIPC(async (command) => {
		asked.push(command);
		if (command === 'needs_first_start') return true;
		if (command === 'finish_first_start' && isFull) throw { kind: 'library', message: 'The disk is full.' };
		if (command === 'add_account') {
			adding += 1;
			await Promise.resolve();
			const isAlone = adding === 1;
			adding -= 1;
			throw { kind: 'online', message: isAlone ? 'The site is away.' : 'Cancelled.' };
		}
		return null;
	});
	const firstStart = new FirstStart();
	await firstStart.load();
	expect(firstStart.isOpen).toBe(true);

	const names: Answers['names'] = [
		{ site: 'chesscom', name: 'anna' },
		{ site: 'lichess', name: 'anna' }
	];
	const answers = { names, goals: null };
	expect(await firstStart.finish(answers)).toBe('The disk is full.');
	expect(firstStart.isOpen).toBe(true);
	expect(asked).not.toContain('add_account');

	isFull = false;
	expect(await firstStart.finish(answers)).toBeNull();
	expect(firstStart.isOpen).toBe(false);
	await vi.waitFor(() => expect(problems).toEqual(['The site is away.', 'The site is away.']));
});
