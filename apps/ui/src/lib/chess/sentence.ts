/** Moves within a sentence of `messages/en.json`. */

/** Unicode's marks around a text that reads from left to right, whatever is around it. */
const [OPEN, CLOSE] = ['\u2066', '\u2069'];

/** A move as it goes into a message that `Sentence.svelte` shows. */
export const inSentence = (san: string): string => OPEN + san + CLOSE;

/** The text with its moves apart. */
export function partsOf(text: string): { isMove: boolean; text: string }[] {
	const parts = text.split(OPEN).flatMap((part, i) => {
		if (i === 0) return [{ isMove: false, text: part }];
		const [move = '', ...rest] = part.split(CLOSE);
		return [
			{ isMove: true, text: move },
			{ isMove: false, text: rest.join(CLOSE) }
		];
	});
	return parts.filter(({ text }) => text !== '');
}
