import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import { APP_NAME } from '#lib/app-name.ts';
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

it('has the name of the app from its configuration only', () => {
	const texts = Object.entries(messages).filter(([key]) => key !== 'board_pieces_chesson_regular');
	expect(texts.filter(([, text]) => JSON.stringify(text).includes(APP_NAME))).toEqual([]);
});
