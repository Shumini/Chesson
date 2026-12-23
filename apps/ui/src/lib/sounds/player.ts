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

let context: AudioContext | undefined;
const buffers = new Map<SoundName, AudioBuffer>();
let playing: AudioBufferSourceNode | undefined;

function bufferOf(context: AudioContext, name: SoundName): AudioBuffer {
	let buffer = buffers.get(name);
	if (!buffer) {
		const { rate, samples } = readWav(FILES[name]);
		buffer = context.createBuffer(1, samples.length, rate);
		buffer.copyToChannel(samples, 0);
		buffers.set(name, buffer);
	}
	return buffer;
}

/** Plays a sound at a volume from 0 to 1, instead of the one that still plays. */
export async function playSound(name: SoundName, volume: number): Promise<void> {
	try {
		context ??= new AudioContext();
		playing?.stop();
		const source = context.createBufferSource();
		playing = source;
		source.buffer = bufferOf(context, name);
		const gain = context.createGain();
		gain.gain.value = volume;
		source.connect(gain).connect(context.destination);
		// A context that runs keeps the computer's sound awake, so it rests in between.
		source.onended = () => {
			if (playing === source) void context?.suspend().catch(() => {});
		};
		source.start();
		await context.resume();
	} catch (e) {
		// The app works as well on a computer without sound.
		console.warn('The sound could not be played.', e);
	}
}
