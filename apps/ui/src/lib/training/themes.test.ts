import { expect, it } from 'vitest';
import { grouped, percentSolved, themeName } from './themes.ts';

const of = (theme: string, attempts = 0, solved = 0) => ({ theme, attempts, solved, isInPack: true });

it('names the themes, and one that is new at Lichess by its own name', () => {
	expect(themeName('mateIn2')).toBe('Mate in 2');
	expect(themeName('windmillAttackIn3')).toBe('Windmill attack in3');
});

// Verifies: FR-TAC-03
it('shows every theme once, in its group, with its results', () => {
	const groups = grouped([of('windmill'), of('endgame', 3, 1), of('pin'), of('fork', 8, 7)]);
	expect(groups).toEqual([
		{ name: 'Tactics', themes: [of('fork', 8, 7), of('pin')] },
		{ name: 'Part of the game', themes: [of('endgame', 3, 1)] },
		{ name: 'Other', themes: [of('windmill')] }
	]);
});

it('says 100% only when everything was solved', () => {
	expect(percentSolved(of('fork', 200, 199))).toBe(99);
	expect(percentSolved(of('fork', 3, 3))).toBe(100);
	expect(percentSolved(of('fork'))).toBe(0);
});
