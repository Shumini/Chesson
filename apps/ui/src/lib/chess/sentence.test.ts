import { expect, it } from 'vitest';
import { inSentence, partsOf } from './sentence.ts';

// Verifies: FR-UI-04
it('finds the moves in a sentence', () => {
	const text = `Allows ${inSentence('Bxe5')}, which wins a pawn.`;
	expect(partsOf(text)).toEqual([
		{ isMove: false, text: 'Allows ' },
		{ isMove: true, text: 'Bxe5' },
		{ isMove: false, text: ', which wins a pawn.' }
	]);
	expect(partsOf(`${inSentence('Nf3')}${inSentence('O-O')}`).map(({ text }) => text)).toEqual(['Nf3', 'O-O']);
	expect(partsOf('No moves here.')).toEqual([{ isMove: false, text: 'No moves here.' }]);
});
