import { describe, expect, it } from 'vitest';
import { sanToSpeech } from '#lib/chess/speech.ts';

// Verifies: NFR-A11Y-03
describe('sanToSpeech', () => {
	it.each([
		['e4', 'e4'],
		['Nf3', 'knight to f3'],
		['exd5', 'e takes d5'],
		['Nxe5+', 'knight takes e5, check'],
		['Qh4#', 'queen to h4, checkmate'],
		['Nbd7', 'knight b to d7'],
		['R1e2', 'rook 1 to e2'],
		['Qh4xe1', 'queen h4 takes e1'],
		['e8=Q', 'e8, promotes to queen'],
		['bxa1=N+', 'b takes a1, promotes to knight, check'],
		['O-O', 'short castle'],
		['O-O-O+', 'long castle, check']
	])('reads %s as "%s"', (san, spoken) => {
		expect(sanToSpeech(san)).toBe(spoken);
	});

	it('returns text that is not SAN unchanged', () => {
		expect(sanToSpeech('e2e4')).toBe('e2e4');
		expect(sanToSpeech('Ke9')).toBe('Ke9');
		expect(sanToSpeech('')).toBe('');
	});
});
