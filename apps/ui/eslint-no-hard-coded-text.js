/**
 * Texts for the player come from `messages/en.json`, so that they can be translated (NFR-I18N-01). This rule finds
 * those that don't: in the markup, in attributes, and in strings that read like words for a person.
 */

const LETTERS = /\p{L}{2}/u;
/** A capitalized word at the start, or two words in a row. */
const PROSE = /^\s*\p{Lu}\p{Ll}+|\p{L}{2,}[,.;]? \p{L}/u;
/** Names, which are the same in every language. */
const NAMES = /^(?:Chesson|Chess\.com|Lichess|PGN|FEN)$/;
/** Shortcuts as in `keys.ts`, the names of their keys in the browser, and positions as FEN. */
const CODES = /^(?:Mod|Control|Meta|Shift)$|^Mod\+|^[\dPNBRQK/]+ [wb] /i;
/** Attributes that a person reads or hears, whatever is in them. */
const READ =
	/^(?:aria-(?:label|description|placeholder|roledescription|valuetext)|alt|label|placeholder|title)$/;
/** Attributes with text for the machine that can look like prose. */
const TECHNICAL = /^(?:class|style|d|viewBox|data-.*)$/;
/** Functions that take class names, selectors or key names, or whose text only developers see. */
const TECHNICAL_CALLS =
	/^(?:cn|tv|querySelector|querySelectorAll|closest|matches|startsWith|warn|error|MediaQuery|Error)$/;

/** Whether the string is for the machine because of where it stands. */
function isTechnical(node) {
	for (let at = node, parent = node.parent; parent; at = parent, parent = parent.parent) {
		switch (parent.type) {
			case 'ImportDeclaration':
			case 'ExportAllDeclaration':
			case 'TSLiteralType':
			case 'SvelteStyleDirective':
				return true;
			case 'ExportNamedDeclaration':
				return at === parent.source;
			case 'SwitchCase':
				if (at === parent.test) return true;
				break;
			case 'BinaryExpression':
				return parent.operator !== '+';
			case 'Property':
				// A shortcut has the browser's names for the keys, such as `ArrowLeft` and `Home`.
				if (at === parent.key || parent.key.name === 'shortcut') return true;
				break;
			case 'MemberExpression':
				if (at === parent.property) return true;
				break;
			case 'CallExpression':
			case 'NewExpression': {
				const { callee } = parent;
				// `toast.error` is for the player, `console.error` is not.
				if (callee.type === 'MemberExpression' && callee.object.name === 'toast') return false;
				if (TECHNICAL_CALLS.test(callee.property?.name ?? callee.name ?? '')) return true;
				break;
			}
			case 'SvelteAttribute':
				return TECHNICAL.test(parent.key.name);
		}
	}
	return false;
}

/** @type {import('eslint').Rule.RuleModule} */
export default {
	meta: {
		type: 'problem',
		schema: [],
		messages: {
			text: 'Put "{{text}}" into messages/en.json, and use it as a function of #lib/paraglide/messages.js.'
		}
	},
	create(context) {
		const report = (node, text) =>
			context.report({
				node,
				messageId: 'text',
				data: { text: text.trim().replace(/\s+/g, ' ').slice(0, 40) }
			});
		const check = (node, text) => {
			if (PROSE.test(text) && !NAMES.test(text.trim()) && !CODES.test(text) && !isTechnical(node))
				report(node, text);
		};
		return {
			SvelteText(node) {
				if (node.parent.type === 'SvelteStyleElement' || NAMES.test(node.value.trim())) return;
				if (LETTERS.test(node.value)) report(node, node.value);
			},
			SvelteLiteral(node) {
				const name = node.parent.type === 'SvelteAttribute' ? node.parent.key.name : 'style';
				if (TECHNICAL.test(name)) return;
				if ((READ.test(name) ? LETTERS : PROSE).test(node.value)) report(node, node.value);
			},
			Literal(node) {
				if (typeof node.value === 'string') check(node, node.value);
			},
			TemplateElement(node) {
				check(node, node.value.cooked);
			}
		};
	}
};
