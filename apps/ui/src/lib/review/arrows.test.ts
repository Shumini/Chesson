import { expect, it } from 'vitest';
import { consequenceOf } from './arrows.ts';

const back = { kind: 'back' } as const;
const fork = {
	motif: 'fork',
	by: { role: 'n', square: 'e7' },
	targets: [
		{ role: 'k', square: 'g8' },
		{ role: 'r', square: 'c8' }
	],
	isNew: true
} as const;

const arrow = (orig: string, dest: string) => ({ orig, dest, brush: 'threat' });
const circle = (orig: string) => ({ orig, brush: 'threat' });

// Verifies: FR-REV-24
it('shows the answer to a move, and circles the pieces that it goes for', () => {
	const tactic = { ...fork, targets: [...fork.targets] };
	expect(consequenceOf({ kind: 'allows', tactic, gain: back }, 'd5e7')).toEqual([
		circle('g8'),
		circle('c8'),
		arrow('d5', 'e7')
	]);
	const knight = { kind: 'piece', role: 'n', square: 'h4' } as const;
	expect(consequenceOf({ kind: 'allows', tactic: null, gain: knight }, 'f6e4')).toEqual([
		circle('h4'),
		arrow('f6', 'e4')
	]);
	// The arrow alone says it.
	expect(consequenceOf({ kind: 'allows', tactic: null, gain: knight }, 'f5h4')).toEqual([arrow('f5', 'h4')]);
	const unknown = { ...knight, square: null };
	expect(consequenceOf({ kind: 'allows', tactic: null, gain: unknown }, 'f6e4')).toEqual([arrow('f6', 'e4')]);
	expect(consequenceOf({ kind: 'allowsMate', moves: 1, wasThreatened: false }, 'd8h4')).toEqual([
		arrow('d8', 'h4')
	]);
	expect(consequenceOf({ kind: 'weakens', was: 'better', is: 'equal' }, 'e7e8q')).toEqual([
		arrow('e7', 'e8')
	]);
});

// Verifies: FR-REV-24
it('leaves the board to the better move where that is what the explanation is about', () => {
	expect(consequenceOf({ kind: 'misses', tactic: null, gain: back }, 'a7a6')).toEqual([]);
	expect(consequenceOf({ kind: 'missesMate', moves: 2 }, 'a7a6')).toEqual([]);
	// The game is over.
	expect(consequenceOf({ kind: 'stalemates' }, undefined)).toEqual([]);
});
