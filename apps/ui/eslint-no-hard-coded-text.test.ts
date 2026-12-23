import { RuleTester } from 'eslint';
import svelteParser from 'svelte-eslint-parser';
import tsParser from '@typescript-eslint/parser';
import { describe, it } from 'vitest';
import rule from './eslint-no-hard-coded-text.js';

RuleTester.describe = describe;
RuleTester.it = it;

const svelte = {
	filename: 'A.svelte',
	languageOptions: { parser: svelteParser, parserOptions: { parser: tsParser } }
};
const ts = { filename: 'a.ts', languageOptions: { parser: tsParser } };
const errors = [{ messageId: 'text' }];

// Verifies: NFR-I18N-01
new RuleTester().run('no-hard-coded-text', rule, {
	valid: [
		{ ...svelte, code: '<p>{m.games_import()}</p>' },
		{ ...svelte, code: '<p class="text-sm font-medium">{name}, 1. – <b>Chesson</b></p>' },
		{ ...svelte, code: '<p class={["truncate text-sm", a && "font-bold underline"]}>{name}</p>' },
		{ ...svelte, code: '<input type="text" autocapitalize="off" aria-describedby="{id}-help" />' },
		{ ...svelte, code: "<style>p { font: 'Some Font'; }</style>" },
		{ ...ts, code: "if (event.key === 'ArrowLeft') move();" },
		{ ...ts, code: "switch (key) { case 'Home': go(); }" },
		{ ...ts, code: "import x from 'Some thing'; type A = 'Go to';" },
		{ ...ts, code: "console.error('Could not start');" },
		{ ...ts, code: "throw new Error('Not a square');" },
		{ ...ts, code: "const keys = 'Mod+Shift+C';" },
		{ ...ts, code: "const action = { shortcut: 'Home' };" }
	],
	invalid: [
		{ ...svelte, code: '<p>Import games</p>', errors },
		{ ...svelte, code: '<p>{n} games</p>', errors },
		{ ...svelte, code: '<button aria-label="close">{x}</button>', errors },
		{ ...svelte, code: '<Setting help="Nothing is sent." />', errors },
		{ ...svelte, code: "<p>{busy ? 'Looking it up' : ''}</p>", errors },
		{ ...svelte, code: "<button onclick={() => say('Board flipped')}>{x}</button>", errors },
		{ ...ts, code: "toast.error('Could not copy');", errors },
		{ ...ts, code: "export const NAMES = { a: 'Tournament' };", errors },
		{ ...ts, code: 'const text = `${n} games deleted`;', errors },
		{ ...ts, code: "switch (kind) { case 'a': say('It is done'); }", errors }
	]
});
