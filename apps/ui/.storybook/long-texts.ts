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

/** Where the texts are: the template strings, and the parts of a message with something else in the middle of it. */
function* texts(program: unknown): Generator<{ start: number; end: number }> {
	for (const node of nodes(program)) {
		if (node.type === 'TemplateElement') yield node;
		if (node.type !== 'ObjectExpression') continue;
		const properties = node.properties as { key: { name: string }; value: Node & { value?: unknown } }[];
		const part = Object.fromEntries(properties.map(({ key, value }) => [key.name, value]));
		if (part.type?.value === 'text' && part.value?.type === 'Literal') yield part.value;
	}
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
				const places = [...texts(this.parse(code))].sort((a, b) => b.start - a.start);
				for (const { start, end } of places) {
					result = result.slice(0, start) + pseudo(code.slice(start, end)) + result.slice(end);
				}
				if (result === code) this.error('No texts found in what Paraglide wrote.');
				return { code: result, map: null };
			}
		}
	};
}
