import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import capture from './capture.wav?inline';
import check from './check.wav?inline';
import move from './move.wav?inline';
import { readWav } from './player.ts';
import { DEFAULT_SOUNDS, soundOf } from './sounds.svelte.ts';

const stored = vi.hoisted(() => new Map<string, string>());
vi.mock('#lib/bindings.ts', async () => ({
	commands: (await import('../../stories/mock-choices.ts')).mockChoices(stored)
}));

beforeEach(() => {
	stored.clear();
});
afterEach(() => vi.unstubAllGlobals());

/** The app as it starts. */
async function start() {
	vi.resetModules();
	await (await import('#lib/choices.svelte.ts')).loadChoices();
	return (await import('./sounds.svelte.ts')).sounds;
}

// Verifies: FR-UI-08, FR-APP-09
it('keeps the volume and each switch for the next start', async () => {
	const before = await start();
	expect(before.current).toEqual(DEFAULT_SOUNDS);
	const chosen = { on: false, volume: 25, move: false, capture: false, check: false };
	for (const [key, value] of Object.entries(chosen)) before.change({ [key]: value });
	expect((await start()).current).toEqual(chosen);
});

it.each(['{', 'null', '{"volume":"loud","on":1}', '{"volume":400}'])(
	'ignores what it does not know: %s',
	async (saved) => {
		stored.set('sounds', saved);
		expect((await start()).current).toEqual(DEFAULT_SOUNDS);
	}
);

// Verifies: FR-UI-08
describe('soundOf', () => {
	const sound = (san: string, off: string[] = []) =>
		soundOf(
			{ san, isCheck: /[+#]$/.test(san) },
			{ ...DEFAULT_SOUNDS, ...Object.fromEntries(off.map((name) => [name, false])) }
		);

	it('is the most special one of a move', () => {
		expect(['e4', 'O-O', 'e8=Q'].map((san) => sound(san))).toEqual(['move', 'move', 'move']);
		expect(['exd5', 'Qxh7'].map((san) => sound(san))).toEqual(['capture', 'capture']);
		expect(['Bb5+', 'Qxf7#'].map((san) => sound(san))).toEqual(['check', 'check']);
	});

	it('leaves out what is off', () => {
		expect(sound('Qxf7+', ['check'])).toBe('capture');
		expect(sound('Qxf7+', ['check', 'capture'])).toBe('move');
		expect(sound('Qxf7+', ['check', 'capture', 'move'])).toBeNull();
		expect(sound('e4', ['move'])).toBeNull();
		expect(['e4', 'exd5', 'Qxf7#'].map((san) => sound(san, ['on']))).toEqual([null, null, null]);
	});
});

// Verifies: FR-UI-08
describe.each(Object.entries({ move, capture, check }))('the sound %s', (_name, file) => {
	const { rate, samples } = readWav(file);

	it('is short, and neither too loud nor cut off', () => {
		expect(rate).toBe(48_000);
		expect(samples.length / rate).toBeLessThan(0.5);
		const loudest = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
		expect(loudest).toBeGreaterThan(0.3);
		expect(loudest).toBeLessThan(0.9);
		// A sound that starts or ends anywhere else makes a click.
		expect([samples[0], samples.at(-1)]).toEqual([0, 0]);
	});
});
