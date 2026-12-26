import { describe, expect, it } from 'vitest';
import { formatBytes, formatTime } from './locale.ts';

// Verifies: NFR-I18N-03
describe('formatBytes', () => {
	it.each([
		[0, '0 byte'],
		[999, '999 byte'],
		[1000, '1 kB'],
		[4096, '4.1 kB'],
		[48_300_000, '48.3 MB'],
		[2_150_000_000, '2.15 GB'],
		[5e15, '5,000 TB']
	])('%d is %s', (bytes, text) => {
		expect(formatBytes(bytes)).toBe(text);
	});
});

// Verifies: NFR-I18N-03
describe('formatTime', () => {
	it.each([
		[10, '10 seconds'],
		[60, '1 minute'],
		[900, '15 minutes']
	])('%d s is %s', (time, text) => {
		expect(formatTime(time)).toBe(text);
	});
});
