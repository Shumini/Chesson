/**
 * How the app's language writes lists. Numbers and plurals are in the messages themselves (`messages/en.json`).
 *
 * A change of the language loads the page again, so what is set up once, here and elsewhere, stays right.
 */

import { getLocale } from '#lib/paraglide/runtime.js';

const units = new Intl.ListFormat(getLocale(), { type: 'unit', style: 'short' });
const conjunction = new Intl.ListFormat(getLocale(), { type: 'conjunction' });

const seconds = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'second', unitDisplay: 'long' });
const minutes = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'minute', unitDisplay: 'long' });

/** `30 seconds` or `5 minutes`. */
export const formatTime = (time: number): string =>
	time < 60 ? seconds.format(time) : minutes.format(time / 60);

const SIZES = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'];

/** `1.2 MB`. */
export function formatBytes(bytes: number): string {
	const step = Math.min(Math.floor(Math.log10(Math.max(bytes, 1)) / 3), SIZES.length - 1);
	const format = { style: 'unit', unit: SIZES[step], maximumSignificantDigits: 3 } as const;
	return new Intl.NumberFormat(getLocale(), format).format(bytes / 1000 ** step);
}

/** `240 games imported, 3 skipped`. */
export const joined = (parts: readonly string[]): string => units.format(parts);

/** `Rapid and Blitz`. */
export const listed = (parts: readonly string[]): string => conjunction.format(parts);
