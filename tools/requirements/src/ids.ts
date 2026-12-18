// Requirement ID grammar, from section 1.2 of docs/requirements/requirements.md:
// FR-<area>-<nn> (functional), NFR-<quality>-<nn> (non-functional) and UF-<nn> (user flows).
// Areas and qualities are upper-case letters and digits (A11Y, I18N).

/** Matches every requirement ID in a text. Global: reset `lastIndex` or use `matchAll`. */
export const ID_PATTERN = /\b(?:(?:FR|NFR)-[A-Z][A-Z0-9]*-\d{2}|UF-\d{2})\b/g;

/** True when the whole string is one requirement ID. */
export function isRequirementId(text: string): boolean {
	return /^(?:(?:FR|NFR)-[A-Z][A-Z0-9]*-\d{2}|UF-\d{2})$/.test(text);
}

/** Every requirement ID in `text`, in order of appearance, without duplicates. */
export function idsIn(text: string): string[] {
	return [...new Set(Array.from(text.matchAll(ID_PATTERN), (m) => m[0]))];
}
