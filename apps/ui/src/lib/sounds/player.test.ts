import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** The sound outputs that the app opened, the last one at the end. */
let outputs: FakeOutput[] = [];
let canResume = true;
/** How long an output takes to open. */
let opening = 0;

class FakeSource {
	buffer: { duration: number } | null = null;
	onended: (() => void) | null = null;
	#output: FakeOutput;
	#end: ReturnType<typeof setTimeout> | undefined;

	constructor(output: FakeOutput) {
		this.#output = output;
	}
	connect = <T>(to: T): T => to;
	start() {
		if (this.#output.isDead) return;
		this.#output.heard += 1;
		const wait = this.#output.state === 'running' ? 0 : opening;
		this.#end = setTimeout(() => this.onended?.(), wait + this.buffer!.duration * 1000);
	}
	stop() {
		if (this.#output.isDead) return;
		clearTimeout(this.#end);
		setTimeout(() => this.onended?.());
	}
}

class FakeOutput {
	state = 'suspended';
	destination = {};
	heard = 0;
	/** It says that it runs, but plays nothing. */
	isDead = false;

	constructor() {
		outputs.push(this);
	}
	createBufferSource = () => new FakeSource(this);
	createGain = () => ({ gain: { value: 1 }, connect: <T>(to: T): T => to });
	resume = vi.fn(async () => {
		if (!canResume) throw new DOMException('No sound card', 'InvalidStateError');
		if (opening) await new Promise((resolve) => setTimeout(resolve, opening));
		this.state = 'running';
	});
	suspend = vi.fn(async () => {
		this.state = 'suspended';
	});
	close = vi.fn(async () => {
		this.state = 'closed';
	});
}

class FakeBuffer {
	duration: number;
	constructor({ length, sampleRate }: { length: number; sampleRate: number }) {
		this.duration = length / sampleRate;
	}
	copyToChannel() {}
}

let player: typeof import('./player.ts');

beforeEach(async () => {
	vi.useFakeTimers();
	vi.stubGlobal('AudioContext', FakeOutput);
	vi.stubGlobal('AudioBuffer', FakeBuffer);
	vi.spyOn(console, 'warn').mockImplementation(() => {});
	vi.resetModules();
	outputs = [];
	canResume = true;
	opening = 0;
	player = await import('./player.ts');
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
	vi.restoreAllMocks();
});

/** Goes through a game, a move after each pause. */
async function step(moves: number, pause: number) {
	for (let i = 0; i < moves; i++) {
		void player.playSound(i % 3 ? 'move' : 'capture', 0.6);
		await vi.advanceTimersByTimeAsync(pause);
	}
}

// Verifies: FR-UI-08
it.each([50, 1000, 10_000])('keeps the output open from move to move, %d ms apart', async (pause) => {
	await step(40, pause);
	expect(outputs).toHaveLength(1);
	expect(outputs[0]!.heard).toBe(40);
	expect(outputs[0]!.suspend).not.toHaveBeenCalled();
});

it('lets the output rest after the last move, and plays again after that', async () => {
	await step(3, 1000);
	await vi.advanceTimersByTimeAsync(player.REST_AFTER_MS);
	expect(outputs[0]!.state).toBe('suspended');
	await step(1, 1000);
	expect(outputs).toHaveLength(1);
	expect(outputs[0]).toMatchObject({ state: 'running', heard: 4 });
});

// Verifies: FR-UI-08
it.each([200, 5000])('opens a new output when the sounds stop, with moves %d ms apart', async (pause) => {
	await step(5, pause);
	outputs[0]!.isDead = true;
	await step(Math.ceil((player.GRACE_MS + 1000) / pause) + 1, pause);
	expect(outputs).toHaveLength(2);
	expect(outputs[0]!.close).toHaveBeenCalledOnce();
	expect(outputs[1]!.heard).toBeGreaterThan(0);
	await step(20, pause);
	expect(outputs).toHaveLength(2);
});

it('tries again with the next move when the output does not open', async () => {
	canResume = false;
	await step(2, 1000);
	expect(outputs.map(({ state }) => state)).toEqual(['closed', 'closed']);
	canResume = true;
	await step(5, 1000);
	expect(outputs).toHaveLength(3);
	expect(outputs[2]!.heard).toBe(5);
});

it('waits for an output that takes seconds to open', async () => {
	opening = player.OPENING_MS / 2;
	await step(5, 1000);
	await vi.advanceTimersByTimeAsync(player.OPENING_MS);
	expect(outputs).toHaveLength(1);
	expect(outputs[0]!.close).not.toHaveBeenCalled();
});

it('gives up on an output that never opens', async () => {
	opening = 60_000;
	void player.playSound('move', 0.6);
	await vi.advanceTimersByTimeAsync(player.OPENING_MS + 1000);
	expect(outputs[0]!.close).toHaveBeenCalledOnce();
});
