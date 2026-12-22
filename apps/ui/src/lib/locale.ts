/**
 * How the app's language writes lists. Numbers and plurals are in the messages themselves (`messages/en.json`).
 *
 * A change of the language loads the page again, so what is set up once, here and elsewhere, stays right.
 */

import { getLocale } from '#lib/paraglide/runtime.js';

const units = new Intl.ListFormat(getLocale(), { type: 'unit', style: 'short' });
const conjunction = new Intl.ListFormat(getLocale(), { type: 'conjunction' });

/** `240 games imported, 3 skipped`. */
export const joined = (parts: readonly string[]): string => units.format(parts);

/** `Rapid and Blitz`. */
export const listed = (parts: readonly string[]): string => conjunction.format(parts);
