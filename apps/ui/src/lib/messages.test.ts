import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import messages from '../../messages/en.json' with { type: 'json' };

const src = join(import.meta.dirname, '..');

// Verifies: NFR-I18N-01
it('has no text that the app no longer uses', () => {
	const code = readdirSync(src, { recursive: true, encoding: 'utf8' })
		.filter((file) => /\.(?:svelte|ts)$/.test(file) && !/paraglide|stories|\.test\.ts$/.test(file))
		.map((file) => readFileSync(join(src, file), 'utf8'))
		.join('\n');
	const used = new Set(Array.from(code.matchAll(/\bm\.(\w+)/g), ([, key]) => key));
	const keys = Object.keys(messages).filter((key) => key !== '$schema');
	expect(keys.filter((key) => !used.has(key))).toEqual([]);
});
