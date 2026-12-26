import { expect, it } from 'vitest';
import type { GameDto_Serialize as Game } from '#lib/bindings.ts';
import { GAME } from '../../stories/reviewed-game.ts';
import { accuracyIn, dayName, modeOf, momentMove, opponentIn, reasonText, taskTitle } from './format.ts';

const asBlack: Game = { ...GAME, mySide: 'black' };

// Verifies: UF-04
it('says what there is to do', () => {
	const title = (kind: Parameters<typeof taskTitle>[0]['kind'], amount = 10) => taskTitle({ kind, amount });
	expect(title({ kind: 'review', game: asBlack }, 1)).toBe('Review your game against Ann Marlowe');
	expect(title({ kind: 'review', game: null }, 1)).toBe('Review a game');
	expect(title({ kind: 'mistakes' }, 5)).toBe('Correct 5 of your mistakes');
	expect(title({ kind: 'puzzles' })).toBe('Solve 10 puzzles');
	expect(title({ kind: 'theme', theme: 'hangingPiece' }, 3)).toBe('Solve 3 puzzles: Hanging piece');
	expect(title({ kind: 'rush', run: 'threeMinutes' }, 1)).toBe('Play a puzzle rush of 3 minutes');
	expect(title({ kind: 'rush', run: 'survival' }, 1)).toBe('Puzzle rush');
});

// Verifies: FR-TOD-02
it('says why, with the number behind it', () => {
	const reasons = [
		reasonText({ kind: 'accuracy', percent: 61 }),
		reasonText({ kind: 'length', moves: 1 }),
		reasonText({ kind: 'length', moves: 34 }),
		reasonText({ kind: 'mistakes', solved: 3, of: 15 }),
		reasonText({ kind: 'rating', points: 1540 }),
		reasonText({ kind: 'themeShare', percent: 40, attempts: 25 }),
		reasonText({ kind: 'themeTried', attempts: 0 }),
		reasonText({ kind: 'themeTried', attempts: 4 }),
		reasonText({ kind: 'bestRush', score: 14 }),
		reasonText({ kind: 'firstRush', rating: 600 })
	];
	expect(reasons).toEqual([
		'Your accuracy in it was 61%.',
		"It took 1 move, and it isn't reviewed yet.",
		"It took 34 moves, and it isn't reviewed yet.",
		'You have solved 3 of the 15 puzzles from your own games.',
		'They match your puzzle rating of 1540.',
		'You solved 40% of the 25 puzzles that you tried.',
		'You have tried none of these so far.',
		'You have tried 4 of these so far.',
		'Your best is 14.',
		'It would be your first one. The puzzles begin at a rating of 600.'
	]);
});

it('reads a game from the side of the player', () => {
	expect([opponentIn(GAME), opponentIn(asBlack)]).toEqual(['Ben Okafor', 'Ann Marlowe']);
	expect([accuracyIn(GAME), accuracyIn(asBlack)]).toEqual([80, 92]);
	expect(accuracyIn({ ...GAME, whiteAccuracy: null })).toBeNull();
});

it('knows where a task is done', () => {
	expect(modeOf({ kind: 'review', game: GAME })).toBeNull();
	expect(modeOf({ kind: 'mistakes' })).toBe('mistakes');
	expect(modeOf({ kind: 'rush', run: 'fiveMinutes' })).toBe('rush');
	expect(modeOf({ kind: 'puzzles' })).toBe('rated');
	expect(modeOf({ kind: 'theme', theme: 'fork' })).toBe('rated');
});

it('names the day and the move', () => {
	expect(dayName('2026-12-21')).toBe('Monday 21 December');
	expect(momentMove({ fen: '8/8/8/8/8/8/8/8 b - - 0 11', played: 'e3' })).toBe('11. e3');
	expect(momentMove({ fen: '8/8/8/8/8/8/8/8 w - - 0 12', played: 'Qd6' })).toBe('11... Qd6');
});
