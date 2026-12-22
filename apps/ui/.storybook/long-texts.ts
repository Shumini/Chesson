import type { Plugin } from 'vite';

/** A word made 40% longer, as translations of English can be: `Import` becomes `Impooort`. */
function lengthened(word: string): string {
	return word.replace(
		/[aeiouy]/i,
		(vowel) => vowel + vowel.toLowerCase().repeat(Math.ceil(word.length * 0.4))
	);
}

/** A text of the app with every word 40% longer. */
export const pseudo = (text: string): string => text.replace(/\p{L}{2,}/gu, lengthened);

interface Node {
	type: string;
	start: number;
	end: number;
	[key: string]: unknown;
}

function* nodes(value: unknown): Generator<Node> {
	if (Array.isArray(value)) for (const item of value) yield* nodes(item);
	else if (value !== null && typeof value === 'object') {
		if ('type' in value) yield value as Node;
		for (const child of Object.values(value)) yield* nodes(child);
	}
}

/**
 * Shows the app in a language that doesn't exist, whose words are 40% longer than the English ones (NFR-I18N-04). It
 * changes the functions that Paraglide wrote for the English texts, so nothing of it is in the app.
 */
export function longTexts(): Plugin {
	return {
		name: 'chesson:long-texts',
		transform: {
			filter: { id: /\/paraglide\/messages\/en\.js$/ },
			handler(code) {
				let result = code;
				// From the end, so that the places before stay where they are.
				const texts = [...nodes(this.parse(code))].filter(({ type }) => type === 'TemplateElement');
				for (const { start, end } of texts.sort((a, b) => b.start - a.start)) {
					result = result.slice(0, start) + pseudo(code.slice(start, end)) + result.slice(end);
				}
				if (result === code) this.error('No texts found in what Paraglide wrote.');
				return { code: result, map: null };
			}
		}
	};
}
