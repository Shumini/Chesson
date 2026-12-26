import { expect, it } from 'vitest';
import { APP_NAME } from '#lib/app-name.ts';
import { destinationOf } from '#lib/shell/navigation.ts';
import { sectionOf, sections } from './sections.ts';

// Verifies: FR-APP-09
it('has the sections in the order of the index', () => {
	expect(sections.map(({ label }) => label)).toEqual([
		'Profile',
		'Display',
		'Board and pieces',
		'Sounds',
		'Keyboard shortcuts',
		'Engine',
		'Network and background',
		'Your data',
		`About ${APP_NAME}`
	]);
});

it('gives each section an address of its own in Settings', () => {
	expect(new Set(sections.map(({ href }) => href)).size).toBe(sections.length);
	for (const { href } of sections) expect(destinationOf(href)?.id).toBe('settings');
});

it.each([undefined, null, '', 'sound', 'toString'])('knows no section "%s"', (id) => {
	expect(sectionOf(id)).toBeUndefined();
	expect(sectionOf('sounds')?.label).toBe('Sounds');
});
