// Nothing may flash more than three times in a second (WCAG 2.3.1). What moves once can't, so this looks at everything
// that repeats.
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { expect, it } from 'vitest';

const tailwind = readFileSync(createRequire(import.meta.url).resolve('tailwindcss/theme.css'), 'utf8');
const src = join(import.meta.dirname, '../..');
const files = readdirSync(src, { recursive: true, encoding: 'utf8' })
	.filter((file) => /\.(?:svelte|css|ts)$/.test(file) && !/paraglide|stories|\.test\.ts$/.test(file))
	.map((file) => ({ file, text: readFileSync(join(src, file), 'utf8') }));

/** How long one turn may take at the least, in ms, so that it lights up at most three times in a second. */
const SHORTEST = 1000 / 3;

/** The names and lengths of Tailwind's animations that never end. */
const repeating = new Map(
	Array.from(tailwind.matchAll(/--animate-(\w+):\s*\w+ ([\d.]+)s [^;]*infinite/g), ([, name, seconds]) => [
		name!,
		1000 * Number(seconds)
	])
);

// Verifies: NFR-SAFE-04
it('has only slow animations among those that repeat', () => {
	expect([...repeating.keys()]).toContain('pulse');
	const used = files.flatMap(({ text }) =>
		Array.from(text.matchAll(/\banimate-(\w+)/g), ([, name]) => name!)
	);
	const lengths = used.flatMap((name) => repeating.get(name) ?? []);
	expect(lengths).not.toHaveLength(0);
	for (const length of lengths) expect(length).toBeGreaterThanOrEqual(SHORTEST);
});

// Verifies: NFR-SAFE-04
it('has no animation of its own that repeats', () => {
	const own = files.filter(({ text }) =>
		/\binfinite\b|animation-iteration-count:(?!\s*1\b)|iterations:/.test(text)
	);
	expect(own.map(({ file }) => file)).toEqual([]);
});
