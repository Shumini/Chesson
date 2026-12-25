/**
 * Plays short sounds without delay, also one after the other. They are part of the code and are read here: the page may
 * fetch nothing (NFR-SEC-01), and WebKit on Linux has no codec for files of the app.
 */

import capture from './capture.wav?inline';
import check from './check.wav?inline';
import move from './move.wav?inline';

const FILES = { move, capture, check };
export type SoundName = keyof typeof FILES;

export interface Samples {
	rate: number;
	/** From -1 to 1. */
	samples: Float32Array<ArrayBuffer>;
}

/** Reads a WAV file as `design/sounds/make_sounds.py` writes them: a header of 44 bytes, one channel, 16 bits. */
export function readWav(dataUrl: string): Samples {
	const bytes = Uint8Array.from(atob(dataUrl.slice(dataUrl.indexOf(',') + 1)), (char) => char.charCodeAt(0));
	const view = new DataView(bytes.buffer);
	const samples = new Float32Array((bytes.length - 44) / 2);
	for (let i = 0; i < samples.length; i++) samples[i] = view.getInt16(44 + 2 * i, true) / 32768;
	return { rate: view.getUint32(24, true), samples };
}

/**
 * How long the sound output stays open after a sound. Opening it for each move delays the sound, on a busy computer by
 * about 0.2 s, and each time it can fail. An open one keeps the computer awake, so it closes in the end.
 */
export const REST_AFTER_MS = 30_000;
/** A sound that hasn't ended this long after it should have shows that its output is dead. */
export const GRACE_MS = 2_000;
/** The same while the output opens, because a headset or a busy computer can take seconds for that. */
export const OPENING_MS = 10_000;

let context: AudioContext | undefined;
let playing: AudioBufferSourceNode | undefined;
let rest: ReturnType<typeof setTimeout> | undefined;
const buffers = new Map<SoundName, AudioBuffer>();

function bufferOf(name: SoundName): AudioBuffer {
	let buffer = buffers.get(name);
	if (!buffer) {
		const { rate, samples } = readWav(FILES[name]);
		buffer = new AudioBuffer({ length: samples.length, sampleRate: rate });
		buffer.copyToChannel(samples, 0);
		buffers.set(name, buffer);
	}
	return buffer;
}

/**
 * Lets go of an output that plays nothing any more. The next sound opens a new one. This can't help when PipeWire
 * restarts on Linux, because WebKit then blocks the whole page. Tracked in #146.
 */
function drop(dead: AudioContext, why: unknown): void {
	if (context !== dead) return;
	console.warn('The next sound opens the sound output again.', why);
	clearTimeout(rest);
	context = playing = undefined;
	dead.close().catch(() => {});
}

/** Plays a sound at a volume from 0 to 1, instead of the one that still plays. */
export async function playSound(name: SoundName, volume: number): Promise<void> {
	let output: AudioContext;
	try {
		output = context ??= new AudioContext();
	} catch (e) {
		// The app works as well on a computer without sound.
		console.warn('The sound could not be played.', e);
		return;
	}
	// Each sound has its own, so that a player who steps on quickly doesn't put it off.
	let watch: ReturnType<typeof setTimeout> | undefined;
	try {
		clearTimeout(rest);
		playing?.stop();
		const source = output.createBufferSource();
		const buffer = bufferOf(name);
		source.buffer = buffer;
		const gain = output.createGain();
		gain.gain.value = volume;
		source.connect(gain).connect(output.destination);
		watch = setTimeout(
			() => drop(output, new Error('A sound did not end.')),
			buffer.duration * 1000 + (output.state === 'running' ? GRACE_MS : OPENING_MS)
		);
		source.onended = () => {
			clearTimeout(watch);
			if (playing !== source) return;
			rest = setTimeout(() => {
				output.suspend().catch((e: unknown) => drop(output, e));
			}, REST_AFTER_MS);
		};
		source.start();
		playing = source;
		await output.resume();
	} catch (e) {
		clearTimeout(watch);
		drop(output, e);
	}
}
